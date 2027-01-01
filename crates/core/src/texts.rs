//! Everything Glowping says, in one language. The texts are in the folder `languages`; what a file lacks is said in
//! English.

use std::fmt::Display;

use intl_pluralrules::{PluralCategory, PluralRuleType, PluralRules};
use serde_json::Value;
use unic_langid::LanguageIdentifier;

const ENGLISH: &str = include_str!("../../../languages/en.json");
/// Code and content of the languages that come along.
pub const INCLUDED: &[(&str, &str)] = &[
    ("de", include_str!("../../../languages/de.json")),
    ("en", ENGLISH),
    ("es", include_str!("../../../languages/es.json")),
    ("fr", include_str!("../../../languages/fr.json")),
    ("pl", include_str!("../../../languages/pl.json")),
    ("tr", include_str!("../../../languages/tr.json")),
];

pub struct Texts {
    code: String,
    data: Value,
    rules: PluralRules,
}

/// Takes over what `from` has. Parts of a different shape are ignored, so that a mistake in a file breaks nothing.
fn merge(into: &mut Value, from: Value) {
    // A text, or its plural forms. Another language may need more of them than English, or only one.
    let text = |value: &Value| value.is_string() || value["other"].is_string();
    if text(into) {
        if text(&from) {
            *into = from;
        }
        return;
    }
    match (into, from) {
        (Value::Object(old), Value::Object(new)) => {
            for (key, value) in new {
                if let Some(known) = old.get_mut(&key) {
                    merge(known, value);
                }
            }
        }
        (Value::Array(old), Value::Array(new)) if old.len() == new.len() && new.iter().all(Value::is_string) => *old = new,
        _ => {}
    }
}

/// Some texts of the window name Windows. The part `linux` has others for them.
fn replace_for_linux(data: &mut Value) {
    let others = data["linux"].take();
    merge(&mut data["ui"], others);
}

impl Texts {
    /// `code` as in `de` or `pt-BR`. `None` if that is no language or the file is not readable.
    pub fn read(code: &str, json: &str) -> Option<Self> {
        let language: LanguageIdentifier = code.parse().ok()?;
        let mut data: Value = serde_json::from_str(ENGLISH).ok()?;
        merge(&mut data, serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?);
        if cfg!(target_os = "linux") {
            replace_for_linux(&mut data);
        }
        let known = PluralRules::get_locales(PluralRuleType::CARDINAL);
        let plain = LanguageIdentifier::from_parts(language.language, None, None, &[]);
        let rule = [language, plain]
            .into_iter()
            .find(|language| known.contains(language))
            .unwrap_or_else(|| "en".parse().unwrap_or_default());
        let rules = PluralRules::create(rule, PluralRuleType::CARDINAL).ok()?;
        Some(Self { code: code.into(), data, rules })
    }

    pub fn included(code: &str) -> Option<Self> {
        INCLUDED.iter().find(|(known, _)| *known == code).and_then(|(code, json)| Self::read(code, json))
    }

    pub fn code(&self) -> &str {
        &self.code
    }

    /// How the language calls itself.
    pub fn name(&self) -> &str {
        self.data["name"].as_str().unwrap_or(&self.code)
    }

    /// The part for the window.
    pub fn for_window(&self) -> &Value {
        &self.data["ui"]
    }

    fn find(&self, key: &str) -> &Value {
        key.split('.').fold(&self.data, |value, part| &value[part])
    }

    /// The text for a key such as `core.fine.title`.
    pub fn plain(&self, key: &str) -> String {
        self.say(key, &[])
    }

    /// The same with its gaps filled. A value called `n` chooses between singular and plural.
    pub fn say(&self, key: &str, values: &[(&str, &dyn Display)]) -> String {
        let found = self.find(key);
        let text = found.as_str().or_else(|| {
            let number = values.iter().find(|(name, _)| *name == "n").map(|(_, value)| value.to_string());
            let form = match number.and_then(|number| self.rules.select(number.as_str()).ok()) {
                Some(PluralCategory::ZERO) => "zero",
                Some(PluralCategory::ONE) => "one",
                Some(PluralCategory::TWO) => "two",
                Some(PluralCategory::FEW) => "few",
                Some(PluralCategory::MANY) => "many",
                _ => "other",
            };
            found[form].as_str().or(found["other"].as_str())
        });
        let Some(text) = text else { return key.to_string() };
        // In one go, so that a value with braces is not filled again.
        let mut filled = String::with_capacity(text.len() + 32);
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('{') {
            filled.push_str(before);
            match after
                .split_once('}')
                .and_then(|(name, after)| Some((values.iter().find(|(known, _)| *known == name)?.1, after)))
            {
                Some((value, after)) => {
                    filled.push_str(&value.to_string());
                    rest = after;
                }
                None => {
                    filled.push('{');
                    rest = after;
                }
            }
        }
        filled + rest
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        self.find(key)
            .as_array()
            .map(|list| list.iter().filter_map(|text| text.as_str().map(Into::into)).collect())
            .unwrap_or_default()
    }

    /// With one decimal.
    pub fn decimal(&self, value: f32) -> String {
        format!("{value:.1}").replace('.', self.data["format"]["decimal"].as_str().unwrap_or("."))
    }

    /// Small losses keep a decimal, so that one lost packet among a thousand stays visible.
    pub fn percent(&self, value: f32) -> String {
        let number = match value {
            0.0 => "0".into(),
            ..10.0 => self.decimal(value.max(0.1)),
            _ => format!("{value:.0}"),
        };
        self.say("ui.percent", &[("value", &number)])
    }

    /// What separates the columns of a table for Excel: a semicolon wherever the comma is taken by numbers.
    pub fn separator(&self) -> char {
        if self.decimal(0.0).contains(',') {
            ';'
        } else {
            ','
        }
    }
}

#[cfg(test)]
pub mod tests {
    use std::collections::BTreeSet;

    use super::*;

    pub fn german() -> Texts {
        Texts::included("de").unwrap()
    }

    pub fn english() -> Texts {
        Texts::included("en").unwrap()
    }

    /// Every key with the gaps in its text.
    fn keys(path: &str, value: &Value, all: &mut BTreeSet<(String, BTreeSet<String>)>) {
        let gaps = |text: &str| {
            text.split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}').map(|(name, _)| name.to_string()))
                .collect::<BTreeSet<_>>()
        };
        match value {
            Value::String(text) => drop(all.insert((path.into(), gaps(text)))),
            // A singular may leave out the number.
            Value::Object(forms) if forms.contains_key("other") => drop(all.insert((path.into(), gaps(forms["other"].as_str().unwrap())))),
            Value::Object(parts) => parts.iter().for_each(|(key, value)| keys(&format!("{path}.{key}"), value, all)),
            Value::Array(parts) => parts.iter().enumerate().for_each(|(i, value)| keys(&format!("{path}.{i}"), value, all)),
            _ => panic!("{path}"),
        }
    }

    #[test]
    fn every_language_is_complete() {
        let all = |json: &str| {
            let mut found = BTreeSet::new();
            keys("", &serde_json::from_str(json).unwrap(), &mut found);
            found
        };
        let english = all(ENGLISH);
        assert!(english.len() > 300, "{}", english.len());
        for (code, json) in INCLUDED {
            let found = all(json);
            // The format of dates may put its parts in any order, but uses the same.
            assert_eq!(
                found.difference(&english).collect::<Vec<_>>(),
                Vec::<&(String, BTreeSet<String>)>::new(),
                "{code} has more or other gaps"
            );
            assert_eq!(english.difference(&found).collect::<Vec<_>>(), Vec::<&(String, BTreeSet<String>)>::new(), "{code} lacks");
            assert!(Texts::included(code).is_some(), "{code}");
        }
    }

    /// How many texts speak of Windows.
    fn windows(value: &Value) -> usize {
        match value {
            Value::Object(parts) => parts.values().map(windows).sum(),
            Value::Array(parts) => parts.iter().map(windows).sum(),
            _ => usize::from(value.as_str().is_some_and(|text| text.contains("Windows"))),
        }
    }

    #[test]
    fn nothing_under_linux_speaks_of_windows() {
        for (code, json) in INCLUDED {
            let mut data: Value = serde_json::from_str(json).unwrap();
            let others = data["linux"].as_object().unwrap().clone();
            replace_for_linux(&mut data);
            assert!(others.iter().all(|(key, text)| data["ui"][key] == *text), "{code}");
            assert_eq!(windows(&data["ui"]), 0, "{code}");
        }
    }

    #[test]
    fn fills_gaps_and_finds_the_plural() {
        let texts = german();
        assert_eq!(texts.say("core.measuring.text", &[("n", &1)]), "Noch eine Sekunde bis zum Ergebnis.");
        assert_eq!(texts.say("core.measuring.text", &[("n", &7)]), "Noch 7 Sekunden bis zum Ergebnis.");
        assert_eq!(texts.say("core.fine.text", &[("host", &"{host}")]), "Kein Paketverlust bis {host}.");
        assert_eq!(texts.plain("core.nothing.here"), "core.nothing.here");
        // Polish has three forms for whole numbers.
        let polish = Texts::read(
            "pl",
            r#"{"name":"Polski","core":{"measuring":{"text":{"one":"{n} sekunda","few":"{n} sekundy","many":"{n} sekund","other":"{n} sekundy"}}}}"#,
        )
        .unwrap();
        let said: Vec<String> = [1, 3, 5, 22].iter().map(|n| polish.say("core.measuring.text", &[("n", n)])).collect();
        assert_eq!(said, ["1 sekunda", "3 sekundy", "5 sekund", "22 sekundy"]);
        assert_eq!(
            (polish.name(), polish.plain("core.fine.title").as_str()),
            ("Polski", "Everything is fine"),
            "the rest is English"
        );
    }

    #[test]
    fn mistakes_in_a_file_break_nothing() {
        let texts = Texts::read(
            "fr",
            r#"{"name":"Français","core":{"fine":"wrong","file":{"columns":["too","few"]},"unknown":1},"ui":{"back":3,"stop":"Arrêter"}}"#,
        )
        .unwrap();
        assert_eq!(texts.plain("core.fine.title"), "Everything is fine");
        assert_eq!(texts.list("core.file.columns").len(), 12);
        assert_eq!((texts.plain("ui.back").as_str(), texts.plain("ui.stop").as_str()), ("Back", "Arrêter"));
        assert!(Texts::read("fr", "{ broken").is_none() && Texts::read("not a language", "{}").is_none());
    }

    #[test]
    fn numbers_look_like_in_the_language() {
        let (de, en) = (german(), english());
        assert_eq!(
            [de.percent(0.0), de.percent(0.02), de.percent(3.33), de.percent(25.4), en.percent(3.33)],
            ["0 %", "0,1 %", "3,3 %", "25 %", "3.3%"]
        );
        assert_eq!(Texts::included("tr").unwrap().percent(3.33), "%3,3");
        assert_eq!((de.separator(), en.separator()), (';', ','));
    }
}
