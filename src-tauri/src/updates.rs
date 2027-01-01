//! Updates: looks for a newer version and, when asked to, downloads, checks and installs it.
//!
//! Every download has to carry the signature that belongs to the key in `tauri.conf.json`. How the new version gets in place
//! differs from system to system (`installer.rs`).

use std::time::Duration;

use serde::Serialize;
use tauri::{ipc::Channel, AppHandle};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::system::installer;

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
pub fn explain(error: Error) -> &'static str {
    match error {
        Error::Reqwest(_) | Error::Network(_) | Error::ReleaseNotFound => "offline",
        _ => "failed",
    }
}

async fn newest(app: &AppHandle) -> Result<Option<Update>, &'static str> {
    let mut builder = app.updater_builder().timeout(PATIENCE);
    if let Some(entry) = installer::entry() {
        builder = builder.target(entry);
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
    installer::install(&app, &update, data)
}
