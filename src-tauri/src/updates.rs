//! Updates: looks for a newer version and, when asked to, downloads, checks and installs it.
//!
//! Every download has to carry the signature that belongs to the key in `tauri.conf.json`. The installed version runs the new
//! installer; the portable one replaces its own files.

use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde::Serialize;
use tauri::{ipc::Channel, AppHandle};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::{background, portable_dir};

/// The entry for the portable version in the description of the newest release.
const PORTABLE: &str = "windows-x86_64-portable";
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Serialize)]
pub struct Info {
    version: String,
    /// What has changed, as Markdown.
    notes: String,
}

#[derive(Clone, Serialize)]
pub struct Progress {
    done: u64,
    total: Option<u64>,
}

/// The interface has a text for each of these.
fn explain(error: Error) -> &'static str {
    match error {
        Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => "offline",
        _ => "failed",
    }
}

async fn newest(app: &AppHandle) -> Result<Option<Update>, &'static str> {
    let mut builder = app.updater_builder().timeout(PATIENCE);
    if portable_dir().is_some() {
        builder = builder.target(PORTABLE);
    }
    builder.build().map_err(explain)?.check().await.map_err(explain)
}

/// `None` if this is the newest version.
#[tauri::command]
pub async fn look_for_update(app: AppHandle) -> Result<Option<Info>, &'static str> {
    Ok(newest(&app).await?.map(|update| Info {
        version: update.version.clone(),
        notes: update.body.clone().unwrap_or_default(),
    }))
}

/// Ends Glowping and starts the new version. Only returns if something went wrong.
#[tauri::command]
pub async fn install_update(app: AppHandle, progress: Channel<Progress>) -> Result<(), &'static str> {
    let mut update = newest(&app).await?.ok_or("failed")?;
    // Looking has to be quick, the download may take as long as it needs.
    update.timeout = None;
    let mut done = 0;
    let report = |chunk: usize, total| {
        done += chunk as u64;
        let _ = progress.send(Progress { done, total });
    };
    let data = update.download(report, || {}).await.map_err(explain)?;
    if portable_dir().is_some() {
        let program = std::env::current_exe().map_err(|_| "failed")?;
        replace(&program, &data).map_err(|_| "locked")?;
        background::finish_all(&app);
        app.restart();
    }
    background::finish_all(&app);
    update.install(data).map_err(explain)
}

fn beside(path: &Path, more: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(more);
    name.into()
}

/// Puts the files from the archive in place of the old ones. A running program can be renamed, but not overwritten.
fn replace(program: &Path, archive: &[u8]) -> std::io::Result<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut unpack = |name: &str| -> std::io::Result<Vec<u8>> {
        // Some tools write backslashes.
        let found = (0..archive.len()).find(|&i| archive.name_for_index(i).is_some_and(|path| path.rsplit(['/', '\\']).next() == Some(name)));
        let mut data = Vec::new();
        archive.by_index(found.ok_or(std::io::ErrorKind::NotFound)?)?.read_to_end(&mut data)?;
        Ok(data)
    };
    // Whoever has renamed the program keeps that name.
    let files = [
        (program.to_path_buf(), unpack("glowping.exe")?),
        (program.with_file_name("glowping.com"), unpack("glowping.com")?),
    ];
    // Everything is on the disk before the first file is exchanged.
    for (path, data) in &files {
        fs::write(beside(path, ".new"), data)?;
    }
    for (path, _) in &files {
        let old = beside(path, ".old");
        let _ = fs::remove_file(&old);
        let had = path.exists();
        if had {
            fs::rename(path, &old)?;
        }
        if let Err(error) = fs::rename(beside(path, ".new"), path) {
            if had {
                let _ = fs::rename(&old, path);
            }
            return Err(error);
        }
    }
    Ok(())
}

/// Removes what an update of the portable version has left behind. The old program may need a moment to end.
pub fn clean_up() {
    let Ok(program) = std::env::current_exe() else { return };
    let old = [beside(&program, ".old"), beside(&program.with_file_name("glowping.com"), ".old")];
    if portable_dir().is_none() || !old.iter().any(|path| path.exists()) {
        return;
    }
    thread::spawn(move || {
        for _ in 0..20 {
            old.iter().for_each(|path| drop(fs::remove_file(path)));
            if !old.iter().any(|path| path.exists()) {
                return;
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            writer.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn replaces_the_portable_version() {
        let dir = std::env::temp_dir().join(format!("glowping-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let program = dir.join("My Glowping.exe");
        fs::write(&program, "old").unwrap();
        let read = |name: &str| fs::read_to_string(dir.join(name)).unwrap_or_default();

        // Without the program in it nothing is touched.
        assert!(replace(&program, &archive(&[("Glowping/README.txt", "hello")])).is_err());
        assert!(replace(&program, b"no archive").is_err());
        assert_eq!((read("My Glowping.exe").as_str(), fs::read_dir(&dir).unwrap().count()), ("old", 1));

        let fresh = archive(&[("Glowping/portable", ""), ("Glowping\\glowping.exe", "new"), ("Glowping/glowping.com", "console")]);
        replace(&program, &fresh).unwrap();
        assert_eq!([read("My Glowping.exe"), read("glowping.com"), read("My Glowping.exe.old")], ["new", "console", "old"]);
        // Once more, with the remains of the last time still there.
        replace(&program, &fresh).unwrap();
        assert_eq!(read("My Glowping.exe.old"), "new");
        assert!(!dir.join("My Glowping.exe.new").exists() && !dir.join("portable").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
