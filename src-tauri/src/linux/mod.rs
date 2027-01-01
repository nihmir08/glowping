//! What Glowping gets from the Linux desktop, or has to do in its own way there.

pub mod appearance;
pub mod clipboard;
pub mod dialog;
pub mod frame;
pub mod installer;
mod kwin;
pub mod permission;
mod portal;
pub mod terminal;
pub mod toast;

use std::{
    env, fs,
    path::PathBuf,
    process::Command,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use zbus::{
    blocking::{connection::Builder, Connection, Proxy},
    zvariant::{Structure, Value},
};

/// Starting the service takes a fraction of a second. If it does not answer by then, something is wrong with it.
const PATIENCE: Duration = Duration::from_secs(2);

/// Runs something that asks other programs, and gives up if they do not answer.
fn within<T: Send + 'static>(patience: Duration, ask: impl FnOnce() -> T + Send + 'static) -> Result<T, RecvTimeoutError> {
    let (answer, answered) = mpsc::channel();
    thread::spawn(move || answer.send(ask()));
    answered.recv_timeout(patience)
}

fn set(name: &str) -> String {
    env::var(name).unwrap_or_default()
}

/// Is this the desktop we are running on? It may have several names, such as `ubuntu:GNOME`.
fn desktop(name: &str) -> bool {
    set("XDG_CURRENT_DESKTOP").split(':').any(|part| part.eq_ignore_ascii_case(name))
}

/// An AppImage brings along libraries and tells everything it starts to use them. Programs of the system must not.
fn unpacked(mut command: Command) -> Command {
    if let Some(folder) = env::var_os("APPDIR") {
        command.env_remove("GTK_THEME");
        for (name, value) in env::vars_os() {
            let ours = |path: &PathBuf| path.starts_with(&folder);
            if env::split_paths(&value).any(|path| ours(&path)) {
                match env::join_paths(env::split_paths(&value).filter(|path| !ours(path))) {
                    Ok(rest) if !rest.is_empty() => command.env(name, rest),
                    _ => command.env_remove(name),
                };
            }
        }
    }
    command
}

/// Has to run before anything is done with GTK.
pub fn prepare() {
    spare_the_processor();
    let (readers, sharp) = within(PATIENCE, || {
        (accessibility().is_ok(), desktop("GNOME") && scales().is_ok_and(|all| all.iter().all(|scale| *scale == 1.0)))
    })
    .unwrap_or_default();
    // The webview passes the page on to screen readers, and crashes if the service for that cannot be reached.
    if !readers {
        env::set_var("NO_AT_BRIDGE", "1");
    }
    // Under Wayland no program can put itself on top, as the small window wants to. GNOME still lets programs do that in the
    // old way. It only shows those sharply without scaling, so otherwise we stay with Wayland. KDE has a way of its own.
    let given = ["WAYLAND_DISPLAY", "DISPLAY"].iter().all(|name| !set(name).is_empty());
    if sharp && given && set("GDK_BACKEND").is_empty() {
        env::set_var("GDK_BACKEND", "x11,wayland");
    }
}

// The library is there anyway, and nothing else of it is needed here.
extern "C" {
    fn webkit_get_major_version() -> std::ffi::c_uint;
    fn webkit_get_minor_version() -> std::ffi::c_uint;
}

/// Without a graphics card, as in most virtual machines, the webview would still put the whole window together for every
/// picture as if it had one. Measured on a route with moving packets: 139 % of a core, and 25 % in the plain way.
/// Since version 2.54 it is more careful by itself, and the plain way leaves parts of the window empty.
fn spare_the_processor() {
    const PLAIN: &str = "WEBKIT_DISABLE_COMPOSITING_MODE";
    let card = |entry: fs::DirEntry| entry.file_name().to_string_lossy().starts_with("renderD");
    let found = fs::read_dir("/dev/dri").is_ok_and(|entries| entries.flatten().any(card));
    // SAFETY: No preconditions, they return constants of the library.
    let old = unsafe { (webkit_get_major_version(), webkit_get_minor_version()) < (2, 53) };
    if old && !found && set(PLAIN).is_empty() {
        env::set_var(PLAIN, "1");
    }
}

/// Wakes the service for screen readers and knocks there.
fn accessibility() -> zbus::Result<Connection> {
    let bus = "org.a11y.Bus";
    let reply = Connection::session()?.call_method(Some(bus), "/org/a11y/bus", Some(bus), "GetAddress", &())?;
    Builder::address(reply.body().deserialize::<String>()?.as_str())?.build()
}

/// How much GNOME enlarges everything, for each screen.
fn scales() -> zbus::Result<Vec<f64>> {
    let bus = "org.gnome.Mutter.DisplayConfig";
    let reply = Connection::session()?.call_method(Some(bus), "/org/gnome/Mutter/DisplayConfig", Some(bus), "GetCurrentState", &())?;
    let body = reply.body();
    let state: Structure = body.deserialize()?;
    // Serial number, screens, arrangement: of the latter every entry has its place and then the scale.
    let Some(Value::Array(arrangement)) = state.fields().get(2) else {
        return Ok(Vec::new());
    };
    let scale = |entry: &Value| match entry {
        Value::Structure(entry) => entry.fields().get(2).and_then(|scale| f64::try_from(scale).ok()),
        _ => None,
    };
    Ok(arrangement.iter().filter_map(scale).collect())
}

/// Is there anybody who would show an icon next to the clock? GNOME only does with an extension, which Ubuntu brings along.
pub fn shows_icons() -> bool {
    let ask = || {
        let name = "org.kde.StatusNotifierWatcher";
        let watcher = Proxy::new(&Connection::session()?, name, "/StatusNotifierWatcher", name)?;
        watcher.get_property::<bool>("IsStatusNotifierHostRegistered")
    };
    within(Duration::from_millis(500), ask).is_ok_and(|shown| shown.unwrap_or(false))
}

/// What the webview has left behind stays with the program until somebody asks for it.
pub fn give_back_memory() {
    // SAFETY: No preconditions; it only looks for free pages.
    unsafe { libc::malloc_trim(0) };
}

fn token_file(identifier: &str) -> Option<PathBuf> {
    let folder = set("XDG_RUNTIME_DIR");
    (!folder.is_empty()).then(|| PathBuf::from(folder).join(format!("{identifier}.token")))
}

/// Whoever starts a program gives it a token, which allows its window to come to the front. If Glowping is running already,
/// the window belongs to the other process, so the token has to get there.
pub fn pass_on_token(identifier: &str) {
    let token = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"].map(set).into_iter().find(|token| !token.is_empty());
    if let (Some(token), Some(file)) = (token, token_file(identifier)) {
        let _ = fs::write(file, token);
    }
}

pub fn receive_token(identifier: &str) {
    if let Some(file) = token_file(identifier) {
        if let Ok(token) = fs::read_to_string(&file) {
            frame::remember_token(token);
        }
        let _ = fs::remove_file(file);
    }
}
