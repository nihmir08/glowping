//! Messages of Windows, as in the notification center.
//!
//! Windows only shows them for programs it knows. Installed ones are known by their entry in the start menu; for the
//! portable version, and to get the icon right, Glowping introduces itself in the registry of the user.

use std::{
    ptr::{null, null_mut},
    sync::{Mutex, PoisonError},
};

use tauri::{AppHandle, Manager};
use windows::{
    core::{Interface, HSTRING},
    Data::Xml::Dom::XmlDocument,
    Foundation::{IReference, PropertyValue, TypedEventHandler},
    UI::Notifications::{ToastNotification, ToastNotificationManager},
};
use windows_sys::Win32::{
    System::Registry::HKEY_CURRENT_USER,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

use super::registry;
use crate::window;

const ICON: &[u8] = include_bytes!("../../icons/128x128.png");
/// A message that was not noticed for a day is no news any more.
const EXPIRES: i64 = 86_400 * 10_000_000;
/// Set by tests: the message goes straight to the notification center instead of disturbing somebody.
const QUIET: &str = "GLOWPING_QUIET_MESSAGES";

/// Windows forgets to tell about clicks once the message is dropped here.
static SHOWN: Mutex<Vec<ToastNotification>> = Mutex::new(Vec::new());
const KEEP: usize = 20;

fn key(id: &str) -> String {
    format!(r"Software\Classes\AppUserModelId\{id}")
}

fn identity(app: &AppHandle) -> (String, String) {
    let id = app.config().identifier.clone();
    let key = key(&id);
    (id, key)
}

fn introduce(app: &AppHandle) -> String {
    let (id, key) = identity(app);
    let icon = app.state::<crate::Folder>().0.join("icon.png");
    if icon.exists() || std::fs::write(&icon, ICON).is_ok() {
        registry::write(HKEY_CURRENT_USER, &key, "IconUri", &icon.to_string_lossy());
    }
    registry::write(HKEY_CURRENT_USER, &key, "DisplayName", "Glowping");
    id
}

/// Messages can be switched off in the settings of Windows, for everything or for a single program.
pub fn allowed(app: &AppHandle) -> bool {
    const ALL: &str = r"Software\Microsoft\Windows\CurrentVersion\PushNotifications";
    let own = format!(r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\{}", identity(app).0);
    registry::number(HKEY_CURRENT_USER, ALL, "ToastEnabled") != Some(0) && registry::number(HKEY_CURRENT_USER, &own, "Enabled") != Some(0)
}

/// Opens the page in the settings of Windows where they can be switched on.
pub fn open_settings() {
    open("ms-settings:notifications");
}

/// Opens an address with the program responsible for it. Only for fixed ones.
pub fn open(page: &str) {
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, page) = (wide("open"), wide(page));
    // SAFETY: Both texts are terminated and live until the call returns.
    unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), page.as_ptr(), null(), null(), SW_SHOWNORMAL) };
}

/// Takes the entry and all messages back. The portable version leaves nothing behind.
pub fn withdraw(app: &AppHandle) {
    forget(&app.config().identifier);
}

/// The same for a program with this identifier.
pub fn forget(id: &str) {
    let key = key(id);
    if registry::text(HKEY_CURRENT_USER, &key, "DisplayName").is_some() {
        let _ = ToastNotificationManager::History().and_then(|history| history.ClearWithId(&HSTRING::from(id)));
        registry::remove(HKEY_CURRENT_USER, &key);
    }
}

/// Only needed where there are no icons next to the clock.
pub fn stand_in(_: &AppHandle, _title: &str, _text: &str, _tag: &str, _open: &str, _quit: &str) -> windows::core::Result<()> {
    Ok(())
}

/// Messages of this kind may stay in the notification center.
pub fn take_back(_: &str) {}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Shows a message. A click leads to the measurement `target`. A later message with the same tag replaces this one.
pub fn show(app: &AppHandle, title: &str, text: &str, tag: &str, target: Option<u64>, silent: bool) -> windows::core::Result<()> {
    let sound = if silent { r#"<audio silent="true"/>"# } else { "" };
    let xml = format!(
        r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{sound}</toast>"#,
        escape(title),
        escape(text)
    );
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(xml))?;
    let toast = ToastNotification::CreateToastNotification(&document)?;
    toast.SetTag(&HSTRING::from(tag))?;
    let app_id = introduce(app);
    let expires = windows::Foundation::DateTime {
        // Counted from 1601 in steps of 100 nanoseconds.
        UniversalTime: (crate::time::now() + 11_644_473_600_000) * 10_000 + EXPIRES,
    };
    toast.SetExpirationTime(&PropertyValue::CreateDateTime(expires)?.cast::<IReference<windows::Foundation::DateTime>>()?)?;
    if std::env::var_os(QUIET).is_some() {
        toast.SetSuppressPopup(true)?;
    }
    let clicked = app.clone();
    toast.Activated(&TypedEventHandler::new(move |_, _| {
        window::come_back(
            &clicked,
            window::Wish {
                focus: target,
                ..Default::default()
            },
        );
        Ok(())
    }))?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))?.Show(&toast)?;
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    shown.push(toast);
    let old = shown.len().saturating_sub(KEEP);
    shown.drain(..old);
    Ok(())
}
