//! What the interface takes over from Windows. Light and dark it learns from the webview itself.

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

use super::registry;

const ACCENT: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";

/// The two shades of the user's accent color that Windows uses for controls, as `#rrggbb`.
#[derive(Clone, PartialEq, Serialize)]
pub struct Accent {
    dark: String,
    light: String,
}

pub fn accent() -> Option<Accent> {
    // Eight colors of four bytes each, from the lightest to the darkest shade.
    let palette = registry::bytes::<32>(HKEY_CURRENT_USER, ACCENT, "AccentPalette")?;
    let shade = |n: usize| format!("#{:02x}{:02x}{:02x}", palette[n * 4], palette[n * 4 + 1], palette[n * 4 + 2]);
    Some(Accent { dark: shade(1), light: shade(4) })
}

/// Tells the interface about a new accent color as soon as it is chosen in the Windows settings.
pub fn follow_accent(app: AppHandle) {
    std::thread::spawn(move || {
        let mut known = accent();
        registry::watch(HKEY_CURRENT_USER, ACCENT, || {
            let now = accent();
            if now != known {
                let _ = app.emit("accent", &now);
                known = now;
            }
        });
    });
}

/// Mica, the background tinted by the wallpaper, exists since Windows 11.
pub fn mica() -> bool {
    registry::text(HKEY_LOCAL_MACHINE, VERSION, "CurrentBuildNumber")
        .and_then(|build| build.parse::<u32>().ok())
        .is_some_and(|build| build >= 22000)
}

pub fn dark() -> bool {
    registry::number(HKEY_CURRENT_USER, PERSONALIZE, "AppsUseLightTheme") == Some(0)
}
