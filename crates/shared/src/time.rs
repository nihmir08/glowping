//! Points in time as milliseconds since 1970, and how people write them.

use std::time::{SystemTime, UNIX_EPOCH};

use glowping_core::Texts;

use crate::system::moment;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}

/// `31.12.2026, 17:05` or `2026-12-31, 17:05`, as usual in the language.
pub fn local(at: i64, texts: &Texts) -> String {
    let t = moment(at, true);
    let two = |value: u16| format!("{value:02}");
    texts.say("format.date", &[("day", &two(t.day)), ("month", &two(t.month)), ("year", &t.year), ("time", &clock(at))])
}

/// `17:05`
pub fn clock(at: i64) -> String {
    let t = moment(at, true);
    format!("{:02}:{:02}", t.hour, t.minute)
}

/// `2026-12-31 17-05`, for file names.
pub fn file_name(at: i64) -> String {
    let t = moment(at, true);
    format!("{}-{:02}-{:02} {:02}-{:02}", t.year, t.month, t.day, t.hour, t.minute)
}

pub fn utc(at: i64) -> String {
    let t = moment(at, false);
    format!("{}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.year, t.month, t.day, t.hour, t.minute, t.second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_calendar() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_798_732_031_028), "2026-12-31T15:47:11Z");
        assert_eq!(local(1_798_732_031_028, &Texts::included("de").unwrap())[..11], *"31.12.2026,");
    }
}
