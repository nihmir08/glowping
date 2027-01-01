//! The data about places for the map: fetched once from DB-IP when the user opens the map for the first time and agrees.
//! Afterwards nothing leaves this computer: every address is looked up in the file.

use std::{
    fs::{self, File},
    io::Write,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use flate2::write::GzDecoder;
use glowping_core::map::{trace, Clue, Found};
use glowping_data::{exchange_at, place_in, Places};
use serde::{Deserialize, Serialize};

use crate::{net, time};

const SOURCE: &str = "https://download.db-ip.com/free/dbip-city-lite-";
const MEGA: u64 = 1_000_000;

pub struct Atlas {
    file: PathBuf,
    places: Mutex<Option<Places>>,
}

#[derive(Serialize)]
pub struct State {
    /// Milliseconds since 1970; `None` if nothing has been fetched yet.
    created: Option<i64>,
    /// Size on disk in megabytes.
    size: u64,
}

#[derive(Deserialize)]
pub struct Station {
    ip: Option<IpAddr>,
    /// As registered, or what the user typed for the target.
    name: Option<String>,
    /// Best response time.
    best: Option<f32>,
}

impl Atlas {
    pub fn new(folder: &Path) -> Self {
        Self {
            file: folder.join("places.mmdb"),
            places: Mutex::new(None),
        }
    }

    /// Opened with the first question.
    fn places(&self) -> MutexGuard<'_, Option<Places>> {
        let mut places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        if places.is_none() {
            *places = Places::open(&self.file).ok();
        }
        places
    }

    pub fn state(&self) -> State {
        State {
            created: self.places().as_ref().map(Places::created),
            size: fs::metadata(&self.file).map_or(0, |data| data.len() / MEGA),
        }
    }

    /// The place of every station, as far as it can be believed.
    pub fn locate(&self, stations: &[Station]) -> Vec<Option<Found>> {
        let places = self.places();
        let clue = |station: &Station| Clue {
            best: station.best,
            sure: station.ip.and_then(exchange_at).or_else(|| station.name.as_deref().and_then(place_in)),
            vague: station.ip.and_then(|ip| places.as_ref()?.find(ip)),
        };
        trace(&stations.iter().map(clue).collect::<Vec<_>>())
    }

    pub fn remove(&self) {
        // Windows does not delete a file that is still mapped.
        let mut places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        *places = None;
        let _ = fs::remove_file(&self.file);
    }

    /// Fetches the file and unpacks it on the way. `progress` gets the share, 0 to 1. Errors are keys that the
    /// interface translates.
    pub async fn fetch(&self, mut progress: impl FnMut(f32)) -> Result<(), &'static str> {
        let mut answer = None;
        // In the first hours of a month the new file may still be missing.
        for month in months(time::now()) {
            let found = net::stream(&format!("{SOURCE}{month}.mmdb.gz")).await.map_err(|_| "offline")?;
            if found.status().is_success() {
                answer = Some(found);
                break;
            }
        }
        let mut answer = answer.ok_or("failed")?;
        let size = answer.content_length().unwrap_or(60 * MEGA);
        let fresh = self.file.with_extension("new");
        let mut unpack = GzDecoder::new(File::create(&fresh).map_err(|_| "disk")?);
        let (mut received, mut told) = (0, 0.0);
        while let Some(data) = answer.chunk().await.map_err(|_| "offline")? {
            unpack.write_all(&data).map_err(|_| "disk")?;
            received += data.len() as u64;
            let share = received as f32 / size as f32;
            if share - told >= 0.01 {
                told = share;
                progress(share.min(1.0));
            }
        }
        unpack.finish().and_then(|file| file.sync_all()).map_err(|_| "disk")?;
        // Half a file would only be noticed much later.
        Places::open(&fresh).map_err(|_| "failed")?;
        let mut places = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        *places = None;
        fs::rename(&fresh, &self.file).map_err(|_| "disk")
    }
}

/// This month and the one before, as in the names of the files.
fn months(now: i64) -> [String; 2] {
    let text = time::utc(now);
    let (year, month) = (text[..4].parse::<i32>().unwrap_or(2027), text[5..7].parse::<i32>().unwrap_or(1));
    let before = if month == 1 { (year - 1, 12) } else { (year, month - 1) };
    [(year, month), before].map(|(year, month)| format!("{year}-{month:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_month_before() {
        assert_eq!(months(1_798_813_431_696), ["2027-01", "2026-12"]);
        assert_eq!(months(1_798_813_431_696 + 60 * 86_400_000), ["2027-03", "2027-02"]);
    }

    #[test]
    fn without_data_nothing_has_a_place() {
        let atlas = Atlas::new(Path::new("does-not-exist"));
        assert!(atlas.state().created.is_none());
        let station = Station {
            ip: Some([1, 1, 1, 1].into()),
            name: None,
            best: Some(5.0),
        };
        assert_eq!(atlas.locate(&[station]), [None]);
    }
}
