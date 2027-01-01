//! The command `glowping` in every terminal: the folder of the program in the search path of the user.
//!
//! The installer could do that as well, but its scripts cut off long paths and would destroy them.

use std::{path::PathBuf, ptr::null_mut};

use windows_sys::Win32::{
    System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_EXPAND_SZ, REG_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ},
    UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE},
};

use super::registry::wide;
use crate::portable_dir;

const KEY: &str = "Environment";
const VALUE: &str = "Path";

/// Where `glowping.com` is. The portable version leaves no traces, so it has none.
fn folder() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    (portable_dir().is_none() && dir.join("glowping.com").exists()).then_some(dir)
}

/// The path as it is written down, with its kind. `None` if it cannot be read: then it must not be changed either.
fn read() -> Option<(String, u32)> {
    let (key, value) = (wide(KEY), wide(VALUE));
    let (mut kind, mut size) = (REG_EXPAND_SZ, 0u32);
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    // SAFETY: Both names are terminated. Without a buffer only the size is returned.
    let error = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), flags, &mut kind, null_mut(), &mut size) };
    match error {
        0 => {}
        // ERROR_FILE_NOT_FOUND: a user without a path of their own.
        2 => return Some((String::new(), REG_EXPAND_SZ)),
        _ => return None,
    }
    let mut data = vec![0u16; size as usize / 2 + 1];
    let mut size = (data.len() * 2) as u32;
    // SAFETY: The buffer is passed with its real size.
    let error = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), flags, &mut kind, data.as_mut_ptr().cast(), &mut size) };
    if error != 0 {
        return None;
    }
    let length = data.iter().position(|&unit| unit == 0).unwrap_or(data.len());
    Some((String::from_utf16(&data[..length]).ok()?, kind))
}

fn write(path: &str, kind: u32) -> bool {
    let (key, value, data) = (wide(KEY), wide(VALUE), wide(path));
    let kind = if kind == REG_SZ { REG_SZ } else { REG_EXPAND_SZ };
    // SAFETY: Both names are terminated; the text is passed with its real size in bytes.
    if unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr(), kind, data.as_ptr().cast(), (data.len() * 2) as u32) } != 0 {
        return false;
    }
    // Otherwise programs only learn about it after signing in again.
    // SAFETY: The text is terminated and lives until the call returns, which is after a second per window at the latest.
    unsafe { SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, key.as_ptr() as isize, SMTO_ABORTIFHUNG, 1000, null_mut()) };
    true
}

fn same(entry: &str, dir: &str) -> bool {
    let plain = |text: &str| text.trim().trim_matches('"').trim_end_matches('\\').to_lowercase();
    plain(entry) == plain(dir)
}

/// The path with or without the folder. Everything else in it stays exactly as it is.
fn changed(path: &str, dir: &str, wanted: bool) -> String {
    let mut entries: Vec<&str> = path.split(';').filter(|entry| !same(entry, dir)).collect();
    if wanted {
        while entries.last().is_some_and(|entry| entry.is_empty()) {
            entries.pop();
        }
        entries.push(dir);
    }
    entries.join(";")
}

/// `None` if this copy cannot offer the command.
pub fn active() -> Option<bool> {
    let dir = folder()?;
    let dir = dir.to_str()?;
    Some(read()?.0.split(';').any(|entry| same(entry, dir)))
}

pub fn set(wanted: bool) -> bool {
    let Some(dir) = folder() else { return false };
    let (Some(dir), Some((path, kind))) = (dir.to_str(), read()) else { return false };
    // A semicolon in the name of the folder would be taken for two folders.
    if dir.contains(';') || active() == Some(wanted) {
        return active() == Some(wanted);
    }
    write(&changed(&path, dir, wanted), kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_only_its_own_entry() {
        let dir = r"C:\Users\Me\AppData\Local\Glowping";
        let old = r"%USERPROFILE%\bin;C:\Tools\;;D:\Ünïcode";
        let with = changed(old, dir, true);
        assert_eq!(with, format!("{old};{dir}"));
        assert_eq!(changed(&with, dir, false), old);
        assert_eq!(changed(&with, dir, true), with, "only once");
        assert_eq!(changed(&format!(r#""c:\users\me\appdata\local\glowping\";{old};"#), dir, false), format!("{old};"));
        assert_eq!(changed("", dir, true), dir);
        assert_eq!(changed(dir, dir, false), "");
        let long = vec![r"C:\Some\Folder"; 900].join(";");
        assert_eq!(changed(&changed(&long, dir, true), dir, false), long, "longer than installers can cope with");
    }

    #[test]
    fn reads_the_real_path() {
        let (path, kind) = read().unwrap();
        assert!(kind == REG_SZ || kind == REG_EXPAND_SZ);
        assert!(!path.contains('\0'));
        // The tests do not run from a folder with the command.
        assert_eq!(active(), None);
    }
}
