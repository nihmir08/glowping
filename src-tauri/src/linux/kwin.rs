//! Under Wayland only the window manager can put a window on top. The one of KDE takes small scripts for such things.

use std::{fs, path::PathBuf, process, time::Duration};

use zbus::blocking::{Connection, Proxy};

const NAME: &str = "glowping-on-top";

/// `false` if KDE did not do it.
pub fn keep_above(wanted: bool) -> bool {
    super::within(Duration::from_millis(800), move || run(wanted)).is_ok_and(|result| result.is_ok())
}

fn run(wanted: bool) -> zbus::Result<()> {
    let id = process::id();
    // `clientList` is what Plasma 5 calls it.
    let script = format!("for (const w of workspace.windowList ? workspace.windowList() : workspace.clientList()) if (w.pid === {id}) w.keepAbove = {wanted};");
    let file = PathBuf::from(super::set("XDG_RUNTIME_DIR")).join(format!("{NAME}-{id}.js"));
    fs::write(&file, script).map_err(|error| zbus::Error::InputOutput(error.into()))?;

    let connection = Connection::session()?;
    let manager = Proxy::new(&connection, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting")?;
    let _ = manager.call_method("unloadScript", &(NAME));
    let number: i32 = manager.call("loadScript", &(file.to_string_lossy().as_ref(), NAME))?;
    let start = |place: String| connection.call_method(Some("org.kde.KWin"), place, Some("org.kde.kwin.Script"), "run", &());
    let started = start(format!("/Scripting/Script{number}")).or_else(|_| start(format!("/{number}")));
    let _ = manager.call_method("unloadScript", &(NAME));
    let _ = fs::remove_file(file);
    started.map(drop)
}
