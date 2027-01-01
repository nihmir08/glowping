//! How Glowping looks: like Windows, like one of the themes that come along, or like a CSS file of the user.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Theme};

use crate::{settings::Settings, Folder};

/// File name and content, as in the folder `themes` of the project.
const INCLUDED: [(&str, &str); 3] = [
    ("neon-glass", include_str!("../../themes/neon-glass.css")),
    ("midnight", include_str!("../../themes/midnight.css")),
    ("retro", include_str!("../../themes/retro.css")),
];
const TEMPLATE: &str = include_str!("../../themes/template.css");
/// Nobody writes this much by hand; embedded pictures and fonts have room.
const MOST: u64 = 8_000_000;
const INTERVAL: Duration = Duration::from_secs(1);

/// Set with `--no-theme`, in case a theme has made everything unreadable.
pub static PLAIN: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Dark,
    Light,
}

impl From<Mode> for Theme {
    fn from(mode: Mode) -> Self {
        match mode {
            Mode::Dark => Self::Dark,
            Mode::Light => Self::Light,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    /// Name of an included theme, or a file name with its ending.
    id: String,
    name: String,
    /// The user's own.
    own: bool,
    /// The theme only fits this mode.
    mode: Option<Mode>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Look {
    css: String,
    pub mode: Option<Mode>,
}

/// Repairs what often goes wrong in files written by hand or by an AI: lines of the header outside the comment, and the
/// frame around code from a chat. A single such line would make the browser drop the whole rule behind it. The stray
/// header lines are put into a comment in front, where they belong.
fn repair(css: &str) -> String {
    let (mut stray, mut rest) = (Vec::new(), String::with_capacity(css.len()));
    let (mut depth, mut comment) = (0, false);
    for line in css.trim_start_matches('\u{feff}').lines() {
        let text = line.trim();
        if depth == 0 && !comment {
            if text.starts_with("```") {
                continue;
            }
            let header = text.split_once(':').is_some_and(|(key, value)| {
                matches!(key.trim().to_ascii_lowercase().as_str(), "name" | "mode" | "author" | "version" | "description") && !value.contains(['{', '}'])
            });
            if header {
                stray.push(text.trim_end_matches(';').replace("*/", ""));
                continue;
            }
        }
        let mut signs = text.chars().peekable();
        while let Some(sign) = signs.next() {
            match sign {
                '*' if comment && signs.peek() == Some(&'/') => comment = false,
                _ if comment => {}
                '/' if signs.peek() == Some(&'*') => {
                    comment = true;
                    signs.next();
                }
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        rest.push_str(line);
        rest.push('\n');
    }
    if stray.is_empty() {
        return rest;
    }
    let inside = first_comment(&rest).unwrap_or_default();
    format!("/* {}\n{inside} */\n{rest}", stray.join("\n"))
}

fn first_comment(css: &str) -> Option<&str> {
    css.trim_start_matches('\u{feff}')
        .trim_start()
        .strip_prefix("/*")?
        .split_once("*/")
        .map(|(comment, _)| comment)
}

/// Reads `name` and `mode` from the first comment.
fn head(css: &str, fallback: &str) -> (String, Option<Mode>) {
    let comment = first_comment(css).unwrap_or_default();
    let value = |key: &str| {
        comment.lines().find_map(|line| {
            let (found, value) = line.trim().trim_start_matches('*').split_once(':')?;
            found.trim().eq_ignore_ascii_case(key).then(|| value.trim().to_string())
        })
    };
    let mode = value("mode").and_then(|mode| match mode.to_ascii_lowercase().as_str() {
        "dark" => Some(Mode::Dark),
        "light" => Some(Mode::Light),
        _ => None,
    });
    let name: String = value("name").unwrap_or_default().chars().take(60).collect();
    (if name.is_empty() { fallback.into() } else { name }, mode)
}

fn folder(app: &AppHandle) -> PathBuf {
    app.state::<Folder>().0.join("themes")
}

/// Only plain names of CSS files, nothing that leads out of the folder.
fn file(folder: &Path, id: &str) -> Option<PathBuf> {
    let plain = id.to_ascii_lowercase().ends_with(".css") && !id.contains(['/', '\\', ':']);
    Some(folder.join(id)).filter(|path| plain && fs::metadata(path).is_ok_and(|data| data.is_file() && data.len() <= MOST))
}

fn read(folder: &Path, id: &str) -> Option<String> {
    if let Some((_, css)) = INCLUDED.iter().find(|(name, _)| *name == id) {
        return Some((*css).into());
    }
    fs::read(file(folder, id)?).ok().map(|data| repair(&String::from_utf8_lossy(&data)))
}

fn list(folder: &Path) -> Vec<Entry> {
    let entry = |id: &str, css: &str, own: bool| {
        let (name, mode) = head(css, id.trim_end_matches(".css"));
        Entry { id: id.into(), name, own, mode }
    };
    let mut all: Vec<Entry> = INCLUDED.iter().map(|(id, css)| entry(id, css, false)).collect();
    let files = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|found| found.file_name().into_string().ok());
    let mut own: Vec<Entry> = files.filter_map(|id| read(folder, &id).map(|css| entry(&id, &css, true))).collect();
    own.sort_by_key(|entry| entry.name.to_lowercase());
    all.extend(own);
    all
}

pub fn all(app: &AppHandle) -> Vec<Entry> {
    list(&folder(app))
}

/// What applies right now. The mode of a theme comes before the one that was chosen.
pub fn current(app: &AppHandle) -> Look {
    let settings = app.state::<Arc<Settings>>();
    let chosen = settings.mode();
    if PLAIN.load(Ordering::Relaxed) {
        return Look { css: String::new(), mode: chosen };
    }
    let css = read(&folder(app), &settings.theme()).unwrap_or_default();
    let mode = head(&css, "").1.or(chosen);
    Look { css, mode }
}

/// Passes the current look on to the window. It has to know the mode as well, because Windows paints its background.
pub fn apply(app: &AppHandle) {
    let look = current(app);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_theme(look.mode.map(Into::into));
        let _ = window.emit("look", look);
    }
}

/// Opens the folder for own themes. The first time there is something to start from in it.
pub fn open_folder(app: &AppHandle) {
    let folder = folder(app);
    if fs::create_dir_all(&folder).is_ok() {
        if fs::read_dir(&folder).is_ok_and(|mut files| files.next().is_none()) {
            let _ = fs::write(folder.join("my-theme.css"), TEMPLATE);
        }
        crate::toast::open(&folder.to_string_lossy());
    }
}

/// Shows changes to the file in use as soon as they are saved.
pub fn follow(app: AppHandle) -> std::io::Result<()> {
    let work = move || {
        let mut known: Option<(String, Option<SystemTime>)> = None;
        loop {
            thread::sleep(INTERVAL);
            let id = app.state::<Arc<Settings>>().theme();
            let changed = file(&folder(&app), &id).and_then(|path| fs::metadata(path).ok()?.modified().ok());
            let now = Some((id, changed));
            if known.as_ref().is_some_and(|known| known.0 == now.as_ref().map_or("", |now| &now.0)) && known != now {
                apply(&app);
            }
            known = now;
        }
    };
    thread::Builder::new().name("themes".into()).spawn(work).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_header() {
        assert_eq!(head("/* name: Neon Glass\n * mode: dark\n */ :root{}", "x"), ("Neon Glass".into(), Some(Mode::Dark)));
        assert_eq!(head("\u{feff}/*Name : A: B\r\nMODE: LIGHT*/", "x"), ("A: B".into(), Some(Mode::Light)));
        assert_eq!(head(":root{} /* name: too late */", "file"), ("file".into(), None));
        assert_eq!(head("/* unfinished", "file"), ("file".into(), None));
    }

    #[test]
    fn repairs_common_mistakes() {
        // A real file from another AI: the browser dropped everything because of the line outside the comment.
        let css = repair("/* name: NEBULA\n * Designed for dark mode.\n */\nmode: dark\n\n:root {\n  --accent: #a78bfa;\n  name: kept;\n}\n");
        assert_eq!(head(&css, "x"), ("NEBULA".into(), Some(Mode::Dark)));
        assert!(css.trim_end().ends_with(":root {\n  --accent: #a78bfa;\n  name: kept;\n}"), "{css}");
        assert_eq!(css.matches("mode: dark").count(), 1);
        let css = repair("```css\nname: Chat\n:root { --text: red }\n```\n");
        assert!(head(&css, "x").0 == "Chat" && !css.contains('`') && css.contains(":root { --text: red }"), "{css}");
        let fine = "/* name: A\n * mode: light */\na:hover { b: c }\n@media (x: y) {\n  d { e: f }\n}\n";
        assert_eq!(repair(fine), fine);
    }

    #[test]
    fn included_themes_have_a_name_and_known_variables_only() {
        let base = include_str!("../../src/theme.css");
        for (id, css) in INCLUDED {
            assert_ne!(head(css, id).0, id);
            for name in css.lines().filter_map(|line| line.trim().strip_prefix("--")?.split_once(':')).map(|(name, _)| name) {
                assert!(base.contains(&format!("--{name}:")), "{id}: --{name}");
            }
        }
        // The template offers all of them.
        for name in base.lines().filter_map(|line| line.trim().strip_prefix("--")?.split_once(':')).map(|(name, _)| name) {
            assert!(TEMPLATE.contains(&format!("--{name}:")), "template: --{name}");
        }
    }

    #[test]
    fn finds_own_files_and_nothing_outside() {
        let folder = std::env::temp_dir().join(format!("glowping-themes-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("b.css"), "/* name: Mine */").unwrap();
        fs::write(folder.join("notes.txt"), "no theme").unwrap();
        fs::write(folder.parent().unwrap().join("glowping-outside.css"), "secret").unwrap();
        let own: Vec<(String, String)> = list(&folder).into_iter().filter(|entry| entry.own).map(|entry| (entry.id, entry.name)).collect();
        assert_eq!(own, [("b.css".into(), "Mine".into())]);
        for id in ["../glowping-outside.css", r"..\glowping-outside.css", "notes.txt", "missing.css", "", r"C:\x.css"] {
            assert_eq!(read(&folder, id), None, "{id}");
        }
        fs::remove_dir_all(&folder).unwrap();
        fs::remove_file(folder.parent().unwrap().join("glowping-outside.css")).unwrap();
    }
}
