//! Puts a downloaded update in place, in the way this copy has come to the computer. Packages belong to the system, which
//! therefore asks for the password. An AppImage is a single file of the user and simply replaces itself.

use std::{
    env,
    ffi::OsString,
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    process::Command,
};

use tauri::{utils::config::BundleType, utils::platform::bundle_type, AppHandle, Manager};
use tauri_plugin_updater::{Error, Update};

use crate::background;

/// What `pkexec` returns if the user has closed the question for the password.
const DISMISSED: i32 = 126;

/// Which entry is meant for this copy. The updater finds the one for its kind of package by itself.
pub fn entry() -> Option<&'static str> {
    None
}

/// Starts the new version. Only returns if something went wrong; then everything goes on as before.
pub fn install(app: &AppHandle, update: &Update, data: Vec<u8>) -> Result<(), &'static str> {
    match bundle_type() {
        Some(BundleType::Deb) => package(app, &data, "deb", &["dpkg", "-i"])?,
        // Since version 6 rpm only takes packages signed in its own way. The updater has already checked this one with the
        // key of Glowping, and nothing else gets here.
        Some(BundleType::Rpm) => package(app, &data, "rpm", &["rpm", "-U", "--nosignature"])?,
        Some(BundleType::AppImage) => update.install(data).map_err(|error| match error {
            Error::Io(_) | Error::TempDirNotOnSameMountPoint => "locked",
            other => crate::updates::explain(other),
        })?,
        _ => return Err("failed"),
    }
    background::finish_all(app);
    match env::var_os("APPIMAGE").filter(|_| bundle_type() == Some(BundleType::AppImage)) {
        Some(image) => start_again(app, image),
        None => app.restart(),
    }
}

/// Starts this program again and waits until it is gone: $0 is its number, the rest is what to start.
const AFTERWARDS: &str = r#"n=0; while kill -0 "$0" 2>/dev/null && [ $n -lt 100 ]; do sleep 0.1; n=$((n+1)); done; exec "$@""#;

/// An AppImage passes on where its own libraries are. The new version would take the old ones, which are about to vanish,
/// and not start at all. It also must not come up before this one has gone, or it would take itself for a second start.
fn start_again(app: &AppHandle, image: OsString) -> Result<(), &'static str> {
    let mut command = Command::new("sh");
    command.args(["-c", AFTERWARDS, &std::process::id().to_string()]).arg(image).args(env::args_os().skip(1));
    super::unpacked(command).spawn().map_err(|_| "failed")?;
    app.exit(0);
    Ok(())
}

/// Nothing stays behind here.
pub fn clean_up() {}

fn package(app: &AppHandle, data: &[u8], ending: &str, command: &[&str]) -> Result<(), &'static str> {
    let folder: PathBuf = app.path().app_cache_dir().map_err(|_| "failed")?.join("update");
    // Nobody else may put something in its place while the password is being typed.
    let _ = fs::remove_dir_all(&folder);
    fs::DirBuilder::new().recursive(true).mode(0o700).create(&folder).map_err(|_| "locked")?;
    let file = folder.join(format!("glowping.{ending}"));
    let written = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .and_then(|mut file| file.write_all(data));
    let status = written.and_then(|()| super::unpacked(Command::new("pkexec")).args(command).arg(&file).status());
    let _ = fs::remove_dir_all(&folder);
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) if status.code() == Some(DISMISSED) => Err("canceled"),
        _ => Err("failed"),
    }
}
