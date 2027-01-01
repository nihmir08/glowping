//! Which languages there are: those that come along, and files in the folder `languages` of the user.

use std::{fs, path::Path, sync::Arc};

use glowping_core::{texts::INCLUDED, Texts};
use serde::Serialize;
use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Language {
    /// As in `de` or `pt-BR`.
    code: String,
    name: String,
}

const MOST: u64 = 1_000_000;

/// The user's own file, if there is a readable one with this code.
fn own(folder: Option<&Path>, code: &str) -> Option<Texts> {
    // The code is checked when reading, so it cannot lead out of the folder.
    let plain = code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let path = folder.filter(|_| plain)?.join(format!("{code}.json"));
    fs::metadata(&path).ok().filter(|data| data.len() <= MOST)?;
    Texts::read(code, &fs::read_to_string(path).ok()?)
}

/// A file of the user comes before one that is included: that is how translations are tried out.
fn open(folder: Option<&Path>, code: &str) -> Option<Texts> {
    own(folder, code).or_else(|| Texts::included(code))
}

fn codes(folder: Option<&Path>) -> Vec<String> {
    let mut codes: Vec<String> = INCLUDED.iter().map(|(code, _)| (*code).to_string()).collect();
    let files = folder.and_then(|folder| fs::read_dir(folder).ok()).into_iter().flatten().flatten();
    codes.extend(files.filter_map(|file| file.file_name().to_str()?.strip_suffix(".json").map(Into::into)));
    codes.sort();
    codes.dedup();
    codes
}

pub fn list(folder: Option<&Path>) -> Vec<Language> {
    let named = codes(folder)
        .into_iter()
        .filter_map(|code| open(folder, &code).map(|texts| Language { name: texts.name().into(), code }));
    let mut all: Vec<Language> = named.collect();
    all.sort_by_key(|language| language.name.to_lowercase());
    all
}

/// The language Windows speaks, such as `de-DE`.
fn of_windows() -> String {
    let mut name = [0u16; 85];
    // SAFETY: The buffer is passed with its real size.
    let length = unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), name.as_mut_ptr(), name.len() as i32, 0) };
    String::from_utf16_lossy(&name[..usize::try_from(length - 1).unwrap_or(0).min(name.len())])
}

/// The best match among the codes: the same one, or the same language from another country.
fn closest<'a>(wanted: &str, codes: &'a [String]) -> Option<&'a String> {
    let language = |code: &str| code.split('-').next().unwrap_or_default().to_ascii_lowercase();
    codes
        .iter()
        .find(|code| code.eq_ignore_ascii_case(wanted))
        .or_else(|| codes.iter().find(|code| language(code) == language(wanted)))
}

/// What is set, otherwise the language of Windows, otherwise English.
pub fn choose(folder: Option<&Path>, set: Option<&str>) -> Arc<Texts> {
    let chosen = set.and_then(|code| open(folder, code));
    let found = chosen.or_else(|| closest(&of_windows(), &codes(folder)).and_then(|code| open(folder, code)));
    Arc::new(found.or_else(|| Texts::included("en")).expect("English is always there"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_right_language() {
        let codes: Vec<String> = ["de", "en", "pt-BR"].map(Into::into).into();
        let found = |wanted: &str| closest(wanted, &codes).map(String::as_str);
        assert_eq!(
            (found("de-AT"), found("pt-PT"), found("pt-br"), found("fi-FI")),
            (Some("de"), Some("pt-BR"), Some("pt-BR"), None)
        );
        assert!(of_windows().len() >= 2, "{}", of_windows());
        assert_eq!(choose(None, Some("de")).code(), "de");
    }

    #[test]
    fn takes_files_of_the_user() {
        let folder = std::env::temp_dir().join(format!("glowping-languages-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("it.json"), r#"{"name":"Italiano","ui":{"stop":"Ferma"}}"#).unwrap();
        fs::write(folder.join("broken.json"), "{").unwrap();
        fs::write(folder.join("en.json"), r#"{"ui":{"stop":"Halt"}}"#).unwrap();
        let names: Vec<String> = list(Some(&folder)).into_iter().map(|language| language.name).collect();
        assert_eq!(names, ["Deutsch", "English", "Español", "Français", "Italiano", "Polski", "Türkçe"]);
        assert_eq!(choose(Some(&folder), Some("it")).plain("ui.stop"), "Ferma");
        assert_eq!(choose(Some(&folder), Some("en")).plain("ui.stop"), "Halt");
        assert!(own(Some(&folder), "../it").is_none());
        fs::remove_dir_all(folder).unwrap();
    }
}
