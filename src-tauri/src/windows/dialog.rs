//! The dialog of Windows for saving files. It adjusts the ending by itself if another kind is chosen.

use std::path::PathBuf;

use tauri::WebviewWindow;
use tauri_plugin_dialog::DialogExt;

/// Asks where to save. `kinds` are names and endings, the first one is suggested. Blocks until the user has decided.
pub fn save_file(window: &WebviewWindow, name: &str, kinds: &[(&str, &str)]) -> Result<Option<PathBuf>, String> {
    let dialog = window.dialog().file().set_parent(window).set_file_name(name);
    let dialog = kinds.iter().fold(dialog, |dialog, (name, ending)| dialog.add_filter(*name, &[*ending]));
    Ok(dialog.blocking_save_file().and_then(|chosen| chosen.into_path().ok()))
}
