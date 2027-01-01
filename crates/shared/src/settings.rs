//! What the user has set. The file may be missing; then everything follows the system.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use glowping_core::Texts;
use serde::{Deserialize, Serialize};

use crate::languages::{self, Language};

/// How measurements are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum View {
    /// The table everybody knows from WinMTR.
    #[default]
    Table,
    /// The way through the networks, drawn as a line.
    Route,
    /// All targets at once.
    Board,
    /// The way across the map.
    Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
}

/// What Glowping does while nobody is looking.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Care {
    /// Keep measuring after the window was closed.
    pub background: bool,
    /// Show a message of the system when trouble begins and ends.
    pub notify: bool,
    /// Address of a webhook that gets the same messages; empty for none.
    pub discord: String,
    /// Look for a newer version at the start and every hour.
    pub updates: bool,
}

impl Default for Care {
    fn default() -> Self {
        Self {
            background: false,
            notify: true,
            discord: String::new(),
            updates: true,
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct Values {
    /// `None` follows the system.
    language: Option<String>,
    view: View,
    /// See `themes.rs`; empty for the look of the system.
    theme: String,
    /// `None` follows the system.
    mode: Option<Mode>,
    #[serde(flatten)]
    care: Care,
    /// Already explained where Glowping is after closing the window.
    explained: bool,
    /// Already explained how the small window stays on top where it cannot do so by itself.
    explained_small: bool,
}

pub struct Settings {
    file: Option<PathBuf>,
    languages: Option<PathBuf>,
    texts: Mutex<Arc<Texts>>,
    values: Mutex<Values>,
}

impl Settings {
    /// Without a folder nothing is read or saved.
    pub fn load(dir: Option<&Path>) -> Self {
        let file = dir.map(|dir| dir.join("settings.json"));
        let values: Values = file.as_ref().and_then(|file| serde_json::from_slice(&std::fs::read(file).ok()?).ok()).unwrap_or_default();
        let languages = dir.map(|dir| dir.join("languages"));
        let texts = languages::choose(languages.as_deref(), values.language.as_deref());
        Self {
            file,
            languages,
            texts: Mutex::new(texts),
            values: Mutex::new(values),
        }
    }

    fn values(&self) -> MutexGuard<'_, Values> {
        self.values.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What is set; `None` follows the system.
    pub fn language(&self) -> Option<String> {
        self.values().language.clone()
    }

    pub fn set_language(&self, language: Option<String>) {
        *self.texts.lock().unwrap_or_else(PoisonError::into_inner) = languages::choose(self.languages.as_deref(), language.as_deref());
        self.change(|values| values.language = language);
    }

    pub fn languages(&self) -> Vec<Language> {
        languages::list(self.languages.as_deref())
    }

    /// Everything Glowping says, in the language that applies.
    pub fn texts(&self) -> Arc<Texts> {
        self.texts.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub fn view(&self) -> View {
        self.values().view
    }

    pub fn set_view(&self, view: View) {
        self.change(|values| values.view = view);
    }

    pub fn theme(&self) -> String {
        self.values().theme.clone()
    }

    pub fn mode(&self) -> Option<Mode> {
        self.values().mode
    }

    pub fn set_look(&self, theme: String, mode: Option<Mode>) {
        self.change(|values| (values.theme, values.mode) = (theme, mode));
    }

    pub fn care(&self) -> Care {
        self.values().care.clone()
    }

    pub fn set_care(&self, care: Care) {
        self.change(|values| values.care = care);
    }

    /// `true` only the very first time.
    pub fn explain_background(&self) -> bool {
        let first = !self.values().explained;
        if first {
            self.change(|values| values.explained = true);
        }
        first
    }

    /// The same for the small window.
    pub fn explain_small(&self) -> bool {
        let first = !self.values().explained_small;
        if first {
            self.change(|values| values.explained_small = true);
        }
        first
    }

    fn change(&self, change: impl FnOnce(&mut Values)) {
        let mut values = self.values();
        change(&mut values);
        if let Some(file) = &self.file {
            crate::store::save(file, &*values);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_files_of_older_versions() {
        let values: Values = serde_json::from_str(r#"{"language":"de","view":"board"}"#).unwrap();
        assert!(values.view == View::Board && values.care == Care::default() && values.care.notify);
        let text = serde_json::to_string(&values).unwrap();
        assert!(text.contains(r#""background":false"#), "{text}");
    }
}
