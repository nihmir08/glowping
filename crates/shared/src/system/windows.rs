use windows_sys::Win32::{
    Foundation::{FILETIME, SYSTEMTIME},
    Globalization::{GetUserDefaultGeoName, GetUserDefaultUILanguage, LCIDToLocaleName},
    System::{
        Console::{AttachConsole, ATTACH_PARENT_PROCESS},
        Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    },
};

use super::Moment;

/// Windows counts from 1601.
const EPOCH_DIFFERENCE: i64 = 11_644_473_600_000;

/// Milliseconds since 1970 in local time or in UTC.
pub fn moment(at: i64, local: bool) -> Moment {
    let ticks = ((at + EPOCH_DIFFERENCE) * 10_000) as u64;
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    // SAFETY: Plain data, all pointers are valid for the calls.
    let t = unsafe {
        let mut utc: SYSTEMTIME = std::mem::zeroed();
        FileTimeToSystemTime(&file, &mut utc);
        if local {
            let mut here: SYSTEMTIME = std::mem::zeroed();
            // The rules of that day apply, not today's: summer time is taken into account.
            SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut here);
            here
        } else {
            utc
        }
    };
    Moment {
        year: t.wYear,
        month: t.wMonth,
        day: t.wDay,
        hour: t.wHour,
        minute: t.wMinute,
        second: t.wSecond,
    }
}

/// The language Windows speaks, such as `de-DE`.
pub fn language() -> String {
    let mut name = [0u16; 85];
    // SAFETY: The buffer is passed with its real size.
    let length = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), name.as_mut_ptr(), name.len() as i32, 0) };
    String::from_utf16_lossy(&name[..usize::try_from(length - 1).unwrap_or(0).min(name.len())])
}

/// The country set in Windows, two letters.
pub fn country() -> Option<String> {
    let mut name = [0u16; 8];
    // SAFETY: The buffer is passed with its real size.
    let length = unsafe { GetUserDefaultGeoName(name.as_mut_ptr(), name.len() as i32) };
    // The length includes the end mark. Regions larger than a country are numbers.
    let name = String::from_utf16_lossy(&name[..usize::try_from(length - 1).unwrap_or(0).min(8)]);
    (name.len() == 2).then_some(name)
}

/// A program with a window has no console of its own. Connects to the one it was called from, if there is one.
pub fn console() {
    // SAFETY: No preconditions. Redirected output stays redirected.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}
