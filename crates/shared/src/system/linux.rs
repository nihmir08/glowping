use std::env;

use super::Moment;

/// Milliseconds since 1970 in local time or in UTC.
pub fn moment(at: i64, local: bool) -> Moment {
    let seconds = at.div_euclid(1000);
    // SAFETY: Plain data, all pointers are valid for the calls. Both functions may be used from any thread.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        if local {
            libc::localtime_r(&seconds, &mut t);
        } else {
            libc::gmtime_r(&seconds, &mut t);
        }
        t
    };
    Moment {
        year: (t.tm_year + 1900) as u16,
        month: (t.tm_mon + 1) as u16,
        day: t.tm_mday as u16,
        hour: t.tm_hour as u16,
        minute: t.tm_min as u16,
        second: t.tm_sec as u16,
    }
}

/// `de_DE.UTF-8` becomes `de-DE`. Nothing if no language is meant, as with `C` and `POSIX`.
fn tag(locale: &str) -> Option<String> {
    let plain = locale.split(['.', '@', ':']).next().unwrap_or_default();
    (!matches!(plain, "" | "C" | "POSIX")).then(|| plain.replace('_', "-"))
}

/// The first variable that is set decides, as everywhere under Linux.
fn first(names: &[&str]) -> Option<String> {
    let set = names.iter().filter_map(|name| env::var(name).ok()).find(|value| !value.is_empty());
    set.and_then(|value| tag(&value))
}

/// The language of the desktop or of the shell, such as `de-DE`.
pub fn language() -> String {
    let wanted = first(&["LC_ALL", "LC_MESSAGES", "LANG"]);
    // `LANGUAGE` is a list of preferences that counts only if there is a language at all.
    wanted.map_or_else(|| "en".into(), |wanted| first(&["LANGUAGE"]).unwrap_or(wanted))
}

/// The country set for dates and numbers, two letters.
pub fn country() -> Option<String> {
    let locale = first(&["LC_ALL", "LC_TIME", "LANG"])?;
    locale.split('-').nth(1).filter(|country| country.len() == 2).map(str::to_uppercase)
}

/// Programs started in a terminal are connected to it from the beginning.
pub fn console() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_locales() {
        assert_eq!(tag("de_DE.UTF-8").as_deref(), Some("de-DE"));
        assert_eq!(tag("sr_RS@latin").as_deref(), Some("sr-RS"));
        assert_eq!(tag("pt_BR:pt:en").as_deref(), Some("pt-BR"));
        assert_eq!((tag("C.UTF-8"), tag("POSIX"), tag("")), (None, None, None));
    }
}
