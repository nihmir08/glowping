//! Where in the world an address is, according to the free database of DB-IP (CC BY 4.0, source to be named).
//!
//! The file is not part of the program: it is large, and only those who open the map need it. The system loads just the
//! few pages of it that a lookup touches.

use std::{net::IpAddr, path::Path};

use glowping_core::map::Site;
use maxminddb::{geoip2, MaxMindDbError, Mmap, Reader};

use crate::{
    hubs::{known_city, region_of},
    network_of,
};

pub struct Places(Reader<Mmap>);

/// Exchanges are where their name says.
const EXCHANGES: [(&str, &str, f32, f32); 14] = [
    ("Amsterdam", "Amsterdam", 52.37, 4.90),
    ("Berlin", "Berlin", 52.52, 13.40),
    ("ESPANIX", "Madrid", 40.42, -3.70),
    ("France-IX", "Paris", 48.86, 2.35),
    ("Frankfurt", "Frankfurt", 50.11, 8.68),
    ("Hamburg", "Hamburg", 53.55, 9.99),
    ("London", "London", 51.51, -0.13),
    ("Madrid", "Madrid", 40.42, -3.70),
    ("Milano", "Milano", 45.46, 9.19),
    ("München", "München", 48.14, 11.58),
    ("Stockholm", "Stockholm", 59.33, 18.07),
    ("SwissIX", "Zürich", 47.37, 8.54),
    ("Wien", "Wien", 48.21, 16.37),
    ("Zürich", "Zürich", 47.37, 8.54),
];

impl Places {
    /// # Errors
    /// If the file is missing or damaged.
    pub fn open(path: &Path) -> Result<Self, MaxMindDbError> {
        // SAFETY: Nobody else writes to the file: Glowping replaces it only after this has been dropped.
        unsafe { Reader::open_mmap(path) }.map(Self)
    }

    /// Milliseconds since 1970.
    pub fn created(&self) -> i64 {
        self.0.metadata().build_epoch as i64 * 1000
    }

    pub fn find(&self, ip: IpAddr) -> Option<Site> {
        let found: geoip2::City = self.0.lookup(ip).ok()?.decode().ok()??;
        let (latitude, longitude) = (found.location.latitude?, found.location.longitude?);
        // "Frankfurt am Main (Innenstadt I)": the quarter is more than anybody can know.
        let city = found.city.names.english.unwrap_or_default().split(" (").next().unwrap_or_default();
        let country = found.country.iso_code.unwrap_or_default();
        if let Some(site) = known_city(city).filter(|site| site.country == country) {
            return Some(site);
        }
        Some(region_of(Site {
            city: city.to_string(),
            country: country.to_string(),
            latitude: latitude as f32,
            longitude: longitude as f32,
        }))
    }
}

/// The place of an exchange where networks meet, if the address belongs to one.
pub fn exchange_at(ip: IpAddr) -> Option<Site> {
    let exchange = network_of(ip).filter(|network| network.exchange)?;
    let (_, city, latitude, longitude) = EXCHANGES.iter().find(|(part, ..)| exchange.name.contains(part))?;
    Some(Site {
        city: (*city).into(),
        country: exchange.country.into(),
        latitude: *latitude,
        longitude: *longitude,
    })
}
