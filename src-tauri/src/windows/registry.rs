//! Values in the registry: mostly those that Windows itself keeps there.

use std::ptr::{null, null_mut};

use windows_sys::Win32::System::Registry::{
    RegDeleteTreeW, RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW, RegSetKeyValueW, HKEY, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, REG_SZ, RRF_RT_REG_BINARY,
    RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
};

/// As Windows expects it, with a zero at the end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn read<const N: usize>(root: HKEY, key: &str, value: &str, kind: u32) -> Option<([u8; N], usize)> {
    let mut data = [0u8; N];
    let mut size = N as u32;
    // SAFETY: Both names are terminated; the buffer is passed with its real size.
    let error = unsafe { RegGetValueW(root, wide(key).as_ptr(), wide(value).as_ptr(), kind, null_mut(), data.as_mut_ptr().cast(), &mut size) };
    (error == 0).then_some((data, size as usize))
}

pub fn number(root: HKEY, key: &str, value: &str) -> Option<u32> {
    read::<4>(root, key, value, RRF_RT_REG_DWORD).map(|(data, _)| u32::from_ne_bytes(data))
}

pub fn text(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (data, size) = read::<256>(root, key, value, RRF_RT_REG_SZ)?;
    let units: Vec<u16> = data[..size]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes([pair[0], pair[1]]))
        .take_while(|&unit| unit != 0)
        .collect();
    String::from_utf16(&units).ok()
}

pub fn bytes<const N: usize>(root: HKEY, key: &str, value: &str) -> Option<[u8; N]> {
    read::<N>(root, key, value, RRF_RT_REG_BINARY).filter(|(_, size)| *size == N).map(|(data, _)| data)
}

/// Creates the key if necessary.
pub fn write(root: HKEY, key: &str, value: &str, text: &str) -> bool {
    let data = wide(text);
    // SAFETY: Both names are terminated; the text is passed with its real size in bytes.
    unsafe { RegSetKeyValueW(root, wide(key).as_ptr(), wide(value).as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) == 0 }
}

/// Removes a key with everything in it.
pub fn remove(root: HKEY, key: &str) {
    // SAFETY: The name is terminated.
    unsafe { RegDeleteTreeW(root, wide(key).as_ptr()) };
}

/// Calls `changed` whenever a value in the key changes. Blocks, so it belongs on its own thread; returns only if the
/// key does not exist.
pub fn watch(root: HKEY, key: &str, mut changed: impl FnMut()) {
    let mut handle: HKEY = null_mut();
    // SAFETY: The name is terminated, `handle` is valid for the call. The key stays open as long as the program runs.
    unsafe {
        if RegOpenKeyExW(root, wide(key).as_ptr(), 0, KEY_NOTIFY, &mut handle) != 0 {
            return;
        }
        while RegNotifyChangeKeyValue(handle, 0, REG_NOTIFY_CHANGE_LAST_SET, null::<core::ffi::c_void>().cast_mut(), 0) == 0 {
            changed();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use windows_sys::Win32::System::Registry::{RegDeleteKeyValueW, HKEY_CURRENT_USER, REG_DWORD};

    use super::*;

    #[test]
    fn notices_a_changed_value() {
        let (key, value) = (r"Software\GlowpingTest", "Color");
        let set = |number: u32| {
            // SAFETY: Both names are terminated, the value is passed with its real size.
            assert_eq!(
                unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(value).as_ptr(), REG_DWORD, (&raw const number).cast(), 4,) },
                0
            );
        };
        set(1);
        let (sender, changes) = mpsc::channel();
        std::thread::spawn(move || {
            watch(HKEY_CURRENT_USER, key, || {
                let _ = sender.send(number(HKEY_CURRENT_USER, key, value));
            })
        });
        std::thread::sleep(Duration::from_millis(200));
        set(7);
        assert_eq!(changes.recv_timeout(Duration::from_secs(2)), Ok(Some(7)));
        // SAFETY: As above.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(value).as_ptr()) };
    }

    #[test]
    fn writes_and_removes() {
        let key = r"Software\GlowpingTest\Write";
        assert!(write(HKEY_CURRENT_USER, key, "Name", "Grüße"));
        assert_eq!(text(HKEY_CURRENT_USER, key, "Name").as_deref(), Some("Grüße"));
        remove(HKEY_CURRENT_USER, key);
        assert_eq!(text(HKEY_CURRENT_USER, key, "Name"), None);
    }

    #[test]
    fn reads_the_version_of_windows() {
        use windows_sys::Win32::System::Registry::HKEY_LOCAL_MACHINE;
        let build = text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").unwrap();
        assert!(build.parse::<u32>().unwrap() > 10000, "{build}");
        assert_eq!(text(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "No such value"), None);
    }
}
