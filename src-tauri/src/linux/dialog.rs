//! The dialog of the desktop for saving files. Every desktop offers its own through the portal.

use std::{
    collections::HashMap,
    ffi::{c_char, c_void, CStr},
    path::{Path, PathBuf},
    sync::mpsc::{self, Sender},
    time::Duration,
};

use gtk::{glib::translate::ToGlibPtr, prelude::*};
use tauri::{Url, WebviewWindow};
use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{ObjectPath, OwnedValue, Value},
};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATIENCE: Duration = Duration::from_secs(1);

unsafe extern "C" fn exported(_: *mut gdk_wayland_sys::GdkWaylandWindow, handle: *const c_char, answer: *mut c_void) {
    // SAFETY: GDK passes a terminated text and the sender from `handle_of`, which lives until `forget` is called.
    unsafe { drop((*answer.cast::<Sender<String>>()).send(format!("wayland:{}", CStr::from_ptr(handle).to_string_lossy()))) };
}

unsafe extern "C" fn forget(answer: *mut c_void) {
    // SAFETY: Called once, with the pointer from `handle_of`.
    drop(unsafe { Box::from_raw(answer.cast::<Sender<String>>()) });
}

/// What the portal needs to know to put its dialog in front of our window. Empty if that does not work.
fn handle_of(window: &WebviewWindow) -> String {
    let (answer, answered) = mpsc::channel();
    let owner = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Some(inner) = owner.gtk_window().ok().and_then(|window| window.window()) else {
            return;
        };
        if let Some(inner) = inner.downcast_ref::<gdkx11::X11Window>() {
            let _ = answer.send(format!("x11:{:x}", inner.xid()));
            return;
        }
        let answer = Box::into_raw(Box::new(answer)).cast();
        // SAFETY: Everything else than X11 is Wayland. If the window cannot be passed on, nobody calls back.
        unsafe {
            let inner: *mut gtk::gdk::ffi::GdkWindow = inner.to_glib_none().0;
            if gdk_wayland_sys::gdk_wayland_window_export_handle(inner.cast(), Some(exported), answer, Some(forget)) == 0 {
                forget(answer);
            }
        }
    });
    answered.recv_timeout(PATIENCE).unwrap_or_default()
}

fn release(window: &WebviewWindow) {
    let owner = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Some(inner) = owner.gtk_window().ok().and_then(|window| window.window()) else {
            return;
        };
        if !inner.is::<gdkx11::X11Window>() {
            let inner: *mut gtk::gdk::ffi::GdkWindow = inner.to_glib_none().0;
            // SAFETY: The window belongs to this program.
            unsafe { gdk_wayland_sys::gdk_wayland_window_unexport_handle(inner.cast()) };
        }
    });
}

/// Asks where to save. `kinds` are names and endings, the first one is suggested. Blocks until the user has decided.
pub fn save_file(window: &WebviewWindow, name: &str, kinds: &[(&str, &str)]) -> Result<Option<PathBuf>, String> {
    let parent = handle_of(window);
    let answer = ask(&parent, name, kinds).map_err(|error| error.to_string());
    release(window);
    let Some((path, kind)) = answer? else { return Ok(None) };
    Ok(Some(with_ending(path, kind.as_deref(), kinds)))
}

fn ask(parent: &str, name: &str, kinds: &[(&str, &str)]) -> zbus::Result<Option<(PathBuf, Option<String>)>> {
    let connection = Connection::session()?;
    let token = "glowping";
    let sender = connection.unique_name().map(|name| name.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    // The answer arrives there, and may do so before the call returns.
    let place = ObjectPath::try_from(format!("/org/freedesktop/portal/desktop/request/{sender}/{token}"))?;
    let request = Proxy::new(&connection, PORTAL, place, "org.freedesktop.portal.Request")?;
    let mut answers = request.receive_signal("Response")?;

    let filters: Vec<(&str, Vec<(u32, String)>)> = kinds.iter().map(|(name, ending)| (*name, vec![(0, format!("*.{ending}"))])).collect();
    let options = HashMap::from([
        ("handle_token", Value::from(token)),
        ("modal", Value::from(true)),
        ("current_name", Value::from(name)),
        ("filters", Value::from(filters)),
    ]);
    let chooser = Proxy::new(&connection, PORTAL, "/org/freedesktop/portal/desktop", "org.freedesktop.portal.FileChooser")?;
    chooser.call_method("SaveFile", &(parent, "Glowping", options))?;

    let Some(answer) = answers.next() else { return Ok(None) };
    let (canceled, mut results) = answer.body().deserialize::<(u32, HashMap<String, OwnedValue>)>()?;
    if canceled != 0 {
        return Ok(None);
    }
    let files: Vec<String> = results.remove("uris").and_then(|value| value.try_into().ok()).unwrap_or_default();
    let path = files.first().and_then(|file| Url::parse(file).ok()?.to_file_path().ok());
    let kind = results.remove("current_filter").and_then(|value| <(String, Vec<(u32, String)>)>::try_from(value).ok());
    Ok(path.map(|path| (path, kind.map(|(name, _)| name))))
}

/// The dialog leaves the name alone if another kind is chosen. An ending the user has typed counts more than that.
fn with_ending(path: PathBuf, chosen: Option<&str>, kinds: &[(&str, &str)]) -> PathBuf {
    let (Some((_, usual)), Some((_, wanted))) = (kinds.first(), kinds.iter().find(|(name, _)| Some(*name) == chosen)) else {
        return path;
    };
    if wanted == usual || path.extension().is_some_and(|ending| ending != *usual) {
        return path;
    }
    free(&path.with_extension(wanted))
}

/// The user has only been asked about the other name, so nothing may be overwritten here.
fn free(path: &Path) -> PathBuf {
    let (stem, ending) = (
        path.file_stem().unwrap_or_default().to_string_lossy(),
        path.extension().unwrap_or_default().to_string_lossy(),
    );
    let more = (2..1000).map(|n| path.with_file_name(format!("{stem} ({n}).{ending}")));
    [path.to_path_buf()]
        .into_iter()
        .chain(more)
        .find(|path| !path.exists())
        .unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_kind_decides_unless_the_user_has_typed_another() {
        let dir = std::env::temp_dir().join(format!("glowping-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kinds = [("Web page", "html"), ("Table", "csv"), ("Text", "txt")];
        let end = |name: &str, chosen: Option<&str>| with_ending(dir.join(name), chosen, &kinds).file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(end("1.1.1.1 2027.html", Some("Table")), "1.1.1.1 2027.csv");
        assert_eq!(end("a.html", Some("Web page")), "a.html");
        assert_eq!(end("a.json", Some("Table")), "a.json");
        assert_eq!((end("a.html", None), end("a.html", Some("?"))), ("a.html".into(), "a.html".into()));
        std::fs::write(dir.join("a.csv"), "").unwrap();
        assert_eq!(end("a.html", Some("Table")), "a (2).csv");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
