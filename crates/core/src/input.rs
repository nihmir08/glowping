/// Turns whatever was typed or pasted into a host name or address: `https://github.com/foo`, `github.com:443`
/// and `[2606:4700::1]:80` all work. `None` if nothing usable is left.
pub fn clean_target(raw: &str) -> Option<String> {
    let mut text = raw.trim();
    if let Some((_, rest)) = text.split_once("://") {
        text = rest;
    }
    text = text.split(['/', '?', '#', '\\']).find(|part| !part.is_empty()).unwrap_or("");
    if let Some((_, host)) = text.rsplit_once('@') {
        text = host;
    }
    let host = if let Some(rest) = text.strip_prefix('[') {
        rest.split(']').next().unwrap_or("")
    } else if text.matches(':').count() == 1 {
        // Exactly one colon is a port, more of them are an IPv6 address.
        text.split(':').next().unwrap_or("")
    } else {
        text
    };
    let host = host.trim().trim_end_matches('.');
    let usable = !host.is_empty() && host.len() <= 253 && !host.chars().any(|c| c.is_whitespace() || c.is_control());
    usable.then(|| host.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::clean_target;

    #[test]
    fn takes_the_host_out_of_whatever_was_pasted() {
        for (raw, want) in [
            ("github.com", "github.com"),
            ("  GitHub.com \n", "github.com"),
            ("https://github.com/WinMTR/WinMTR-Official/", "github.com"),
            ("http://user:pw@example.org:8080/x?y#z", "example.org"),
            ("example.org:25565", "example.org"),
            ("example.org.", "example.org"),
            ("1.1.1.1", "1.1.1.1"),
            ("1.1.1.1:53", "1.1.1.1"),
            ("2606:4700:4700::1111", "2606:4700:4700::1111"),
            ("[2606:4700:4700::1111]:443", "2606:4700:4700::1111"),
            ("https://[::1]/", "::1"),
            ("müller.de", "müller.de"),
            ("\\\\nas\\media", "nas"),
        ] {
            assert_eq!(clean_target(raw).as_deref(), Some(want), "{raw}");
        }
    }

    #[test]
    fn refuses_what_cannot_be_a_host() {
        for raw in ["", "   ", "https://", "two words", ":443", "[]", "///"] {
            assert_eq!(clean_target(raw), None, "{raw:?}");
        }
    }
}
