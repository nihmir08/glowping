//! Points in time as milliseconds since 1970, and how people write them.

use std::time::{SystemTime, UNIX_EPOCH};

use glowping_core::Texts;
use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
};

/// Windows counts from 1601.
const EPOCH_DIFFERENCE: i64 = 11_644_473_600_000;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_millis() as i64)
}

fn split(at: i64, local: bool) -> SYSTEMTIME {
    let ticks = ((at + EPOCH_DIFFERENCE) * 10_000) as u64;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    // SAFETY: Plain data, all pointers are valid for the calls.
    unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        FileTimeToSystemTime(&file, &mut utc);
        if !local {
            return utc;
        }
        let mut here: SYSTEMTIME = std::mem::zeroed();
        // The rules of that day apply, not today's: summer time is taken into account.
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here);
        here
    }
}

/// `31.12.2026, 17:05` or `2026-12-31, 17:05`, as usual in the language.
pub fn local(at: i64, texts: &Texts) -> String {
    let t = split(at, true);
    let two = |value: u16| format!("{value:02}");
    texts.say("format.date", &[("day", &two(t.wDay)), ("month", &two(t.wMonth)), ("year", &t.wYear), ("time", &clock(at))])
}

/// `17:05`
pub fn clock(at: i64) -> String {
    let t = split(at, true);
    format!("{:02}:{:02}", t.wHour, t.wMinute)
}

/// `2026-12-31 17-05`, for file names.
pub fn file_name(at: i64) -> String {
    let t = split(at, true);
    format!("{}-{:02}-{:02} {:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

pub fn utc(at: i64) -> String {
    let t = split(at, false);
    format!("{}-{:02}-{:02}T{:02}:{:02}:{:02}Z", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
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
