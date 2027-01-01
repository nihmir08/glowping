//! Messages of the desktop, as every desktop shows them. A click brings the window to the front.

use std::{
    collections::HashMap,
    process::{Command, Stdio},
    sync::{Mutex, MutexGuard, PoisonError},
    thread,
    time::Duration,
};

use gtk::{gio, gio::prelude::*};
use tauri::{AppHandle, Manager};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::Value,
};

use super::{desktop, frame, within};
use crate::{background, window};

const SERVICE: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";
const ICON: &[u8] = include_bytes!("../../icons/128x128.png");
/// Name of our entry in the start menu, which the packages create.
const ENTRY: &str = "Glowping";
const PATIENCE: Duration = Duration::from_millis(500);
/// Set by tests: nothing pops up, the message goes straight to the list.
const QUIET: &str = "GLOWPING_QUIET_MESSAGES";

/// The connection has to stay: GNOME takes back the messages of programs that are gone, and clicks arrive through it.
struct Desk {
    connection: Connection,
    /// Whether marks such as `<b>` are understood, and therefore have to be masked.
    marks: bool,
    shown: HashMap<u32, Shown>,
}

struct Shown {
    tag: String,
    target: Option<u64>,
}

static DESK: Mutex<Option<Desk>> = Mutex::new(None);

fn desk() -> MutexGuard<'static, Option<Desk>> {
    DESK.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens an address or a folder with the program responsible for it. Only for fixed ones.
pub fn open(page: &str) {
    start("xdg-open", &[page]);
}

fn start(program: &str, arguments: &[&str]) {
    let quiet = || Stdio::null();
    if let Ok(mut child) = super::unpacked(Command::new(program))
        .args(arguments)
        .stdin(quiet())
        .stdout(quiet())
        .stderr(quiet())
        .spawn()
    {
        // Somebody has to take note of its end.
        thread::spawn(move || child.wait());
    }
}

/// Opens the page in the settings of the desktop where messages can be switched on.
pub fn open_settings() {
    if desktop("KDE") {
        start("systemsettings", &["kcm_notifications"]);
    } else {
        start("gnome-control-center", &["notifications"]);
    }
}

/// A switch in the settings of GNOME; `None` if there is no such thing here.
fn gnome(schema: &str, place: Option<&str>, key: &str) -> Option<bool> {
    let found = gio::SettingsSchemaSource::default()?.lookup(schema, true)?;
    found
        .has_key(key)
        .then(|| gio::Settings::new_full(&found, None::<&gio::SettingsBackend>, place).boolean(key))
}

/// Messages can be switched off, for everything or for a single program.
pub fn allowed(_: &AppHandle) -> bool {
    if desktop("GNOME") {
        let own = format!("/org/gnome/desktop/notifications/application/{}/", ENTRY.to_lowercase());
        let all = gnome("org.gnome.desktop.notifications", None, "show-banners");
        let ours = gnome("org.gnome.desktop.notifications.application", Some(&own), "enable");
        return all != Some(false) && ours != Some(false);
    }
    // KDE says there whether somebody does not want to be disturbed. Others do not know the question.
    let ask = || Proxy::new(&Connection::session()?, SERVICE, PLACE, SERVICE)?.get_property::<bool>("Inhibited");
    !within(PATIENCE, ask).is_ok_and(|inhibited| inhibited.unwrap_or(false))
}

fn connect(app: &AppHandle) -> zbus::Result<Desk> {
    let connection = Connection::session()?;
    let service = Proxy::new(&connection, SERVICE, PLACE, SERVICE)?;
    let abilities: Vec<String> = service.call("GetCapabilities", &()).unwrap_or_default();
    let mut signals = service.receive_all_signals()?;
    let app = app.clone();
    thread::Builder::new()
        .name("messages".into())
        .spawn(move || {
            while let Some(signal) = signals.next() {
                let header = signal.header();
                let (Some(name), body) = (header.member().map(ToString::to_string), signal.body()) else {
                    continue;
                };
                match name.as_str() {
                    // Comes right before the click it belongs to.
                    "ActivationToken" => {
                        if let Ok((_, token)) = body.deserialize::<(u32, String)>() {
                            frame::remember_token(token);
                        }
                    }
                    "ActionInvoked" => {
                        if let Ok((id, action)) = body.deserialize::<(u32, String)>() {
                            clicked(&app, id, &action);
                        }
                    }
                    "NotificationClosed" => {
                        if let (Ok((id, _)), Some(desk)) = (body.deserialize::<(u32, u32)>(), desk().as_mut()) {
                            desk.shown.remove(&id);
                        }
                    }
                    _ => {}
                }
            }
        })
        .map_err(|error| zbus::Error::InputOutput(error.into()))?;
    Ok(Desk {
        connection,
        marks: abilities.iter().any(|ability| ability == "body-markup"),
        shown: HashMap::new(),
    })
}

fn clicked(app: &AppHandle, id: u32, action: &str) {
    // All programs hear of all clicks.
    let Some(target) = desk().as_ref().and_then(|desk| desk.shown.get(&id)).map(|shown| shown.target) else {
        return;
    };
    if action == "quit" {
        let app = app.clone();
        let _ = app.clone().run_on_main_thread(move || background::quit_all(&app));
        return;
    }
    let wish = window::Wish {
        focus: target,
        ..Default::default()
    };
    window::come_back(app, wish);
}

struct Message<'a> {
    title: &'a str,
    text: &'a str,
    /// A later message with the same tag replaces this one.
    tag: &'a str,
    target: Option<u64>,
    silent: bool,
    /// Name and label. Every message has a click on itself as well.
    buttons: &'a [(&'a str, &'a str)],
}

fn send(app: &AppHandle, message: &Message) -> zbus::Result<()> {
    let icon = app.state::<crate::Folder>().0.join("icon.png");
    if !icon.exists() {
        let _ = std::fs::write(&icon, ICON);
    }
    let mut desk = desk();
    if desk.is_none() {
        *desk = Some(connect(app)?);
    }
    let Some(desk) = desk.as_mut() else { return Ok(()) };
    let quiet = std::env::var_os(QUIET).is_some();
    let text = if desk.marks { escape(message.text) } else { message.text.into() };
    let mut actions = vec!["default", ""];
    actions.extend(message.buttons.iter().flat_map(|(name, label)| [*name, *label]));
    let hints = HashMap::from([
        ("desktop-entry", Value::from(ENTRY)),
        ("suppress-sound", Value::from(message.silent || quiet)),
        // Low ones do not pop up.
        ("urgency", Value::from(u8::from(!quiet))),
        ("resident", Value::from(!message.buttons.is_empty())),
    ]);
    let before = desk.shown.iter().find(|(_, shown)| shown.tag == message.tag).map_or(0, |(id, _)| *id);
    let icon = icon.to_string_lossy().into_owned();
    let request = ("Glowping", before, icon, message.title, text, actions, hints, -1i32);
    let id: u32 = Proxy::new(&desk.connection, SERVICE, PLACE, SERVICE)?.call("Notify", &request)?;
    desk.shown.remove(&before);
    let shown = Shown {
        tag: message.tag.into(),
        target: message.target,
    };
    desk.shown.insert(id, shown);
    Ok(())
}

/// Shows a message. A click leads to the measurement `target`. A later message with the same tag replaces this one.
pub fn show(app: &AppHandle, title: &str, text: &str, tag: &str, target: Option<u64>, silent: bool) -> zbus::Result<()> {
    send(
        app,
        &Message {
            title,
            text,
            tag,
            target,
            silent,
            buttons: &[],
        },
    )
}

/// Takes the place of the icon next to the clock where there is none: a message that stays, with a button to quit.
pub fn stand_in(app: &AppHandle, title: &str, text: &str, tag: &str, open: &str, quit: &str) -> zbus::Result<()> {
    send(
        app,
        &Message {
            title,
            text,
            tag,
            target: None,
            silent: true,
            buttons: &[("open", open), ("quit", quit)],
        },
    )
}

fn close(wanted: impl Fn(&Shown) -> bool) {
    let mut desk = desk();
    let Some(desk) = desk.as_mut() else { return };
    let ids: Vec<u32> = desk.shown.iter().filter(|(_, shown)| wanted(shown)).map(|(id, _)| *id).collect();
    if let Ok(service) = Proxy::new(&desk.connection, SERVICE, PLACE, SERVICE) {
        for id in ids {
            let _ = service.call_method("CloseNotification", &(id));
            desk.shown.remove(&id);
        }
    }
}

/// What the message said is no longer true.
pub fn take_back(tag: &str) {
    close(|shown| shown.tag == tag);
}

/// Takes all messages back. The portable version leaves nothing behind.
pub fn withdraw(_: &AppHandle) {
    close(|_| true);
}

/// Nobody has to introduce themselves here, so there is nothing to forget.
pub fn forget(_: &str) {}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
