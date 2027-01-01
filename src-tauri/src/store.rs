//! The few things that survive a restart: recent targets and where the window was.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};

const MOST: usize = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recent {
    pub host: String,
    /// Milliseconds since 1970.
    pub at: u64,
    pub average: Option<f32>,
    pub loss: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

/// The window comes in two shapes, each with a place of its own.
#[derive(Clone, Copy)]
pub enum Shape {
    Full,
    Mini,
}

impl Shape {
    fn file(self) -> &'static str {
        match self {
            Self::Full => "window.json",
            Self::Mini => "mini.json",
        }
    }
}

pub struct Store {
    dir: PathBuf,
    recent: Mutex<Vec<Recent>>,
}

/// Missing or damaged files simply count as empty: nothing in them is worth an error message.
fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// First writes next to the old file and then swaps them, so that a crash never leaves half a file.
pub fn save(path: &Path, value: &impl Serialize) {
    let fresh = path.with_extension("new");
    let written = serde_json::to_vec(value).map_err(std::io::Error::from).and_then(|data| fs::write(&fresh, data));
    if written.is_ok() {
        let _ = fs::rename(fresh, path);
    }
}

impl Store {
    pub fn open(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let recent = load(&dir.join("recent.json")).unwrap_or_default();
        Self { dir, recent: Mutex::new(recent) }
    }

    fn list(&self) -> MutexGuard<'_, Vec<Recent>> {
        self.recent.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn recent(&self) -> Vec<Recent> {
        self.list().clone()
    }

    /// Puts a target at the top of the list, with its latest result.
    pub fn remember(&self, host: &str, average: Option<f32>, loss: f32) {
        let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as u64);
        let mut list = self.list();
        list.retain(|entry| entry.host != host);
        list.insert(
            0,
            Recent {
                host: host.to_string(),
                at,
                average,
                loss,
            },
        );
        list.truncate(MOST);
        save(&self.dir.join("recent.json"), &*list);
    }

    pub fn forget(&self, host: &str) {
        let mut list = self.list();
        list.retain(|entry| entry.host != host);
        save(&self.dir.join("recent.json"), &*list);
    }

    pub fn place(&self, shape: Shape) -> Option<Place> {
        load(&self.dir.join(shape.file()))
    }

    pub fn save_place(&self, shape: Shape, place: Place) {
        save(&self.dir.join(shape.file()), &place);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_latest_targets_and_survives_damage() {
        let dir = std::env::temp_dir().join(format!("glowping-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = Store::open(dir.clone());
        for n in 0..10 {
            store.remember(&format!("host{n}"), None, 0.0);
        }
        store.remember("host5", Some(12.5), 1.0);
        store.forget("host9");
        let hosts: Vec<_> = Store::open(dir.clone()).recent().into_iter().map(|entry| entry.host).collect();
        assert_eq!(hosts, ["host5", "host8", "host7", "host6", "host4", "host3", "host2"]);

        fs::write(dir.join("recent.json"), "{ broken").unwrap();
        assert_eq!(Store::open(dir.clone()).recent(), []);
        fs::remove_dir_all(dir).unwrap();
    }
}
