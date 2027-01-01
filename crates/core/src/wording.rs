//! Puts verdicts into words, for the window as well as for notifications, reports and the command line.

use serde::{Deserialize, Serialize};

use crate::{
    route::Trouble,
    texts::Texts,
    verdict::{Elsewhere, Part, Verdict},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    Wait,
    Good,
    Note,
    Warn,
    Bad,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Statement {
    pub level: Level,
    pub title: String,
    pub text: String,
}

/// What a measurement says at one moment. Trouble that prevents measuring comes before any verdict.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum State {
    Trouble(Trouble),
    Verdict(Verdict),
}

/// How the first step is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Link {
    #[default]
    Cable,
    Wireless,
    Vpn,
}

impl Link {
    /// For the history.
    pub fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(code: u8) -> Self {
        match code {
            1 => Self::Wireless,
            2 => Self::Vpn,
            _ => Self::Cable,
        }
    }
}

/// What the sentences need to know about a measurement.
#[derive(Clone, Copy, Debug)]
pub struct Subject<'a> {
    pub host: &'a str,
    pub v6: bool,
    pub link: Link,
}

impl State {
    pub fn explain(&self, about: Subject, texts: &Texts) -> Statement {
        match self {
            Self::Trouble(Trouble::Offline) => say(Level::Bad, texts.plain("core.offline.title"), [texts.plain("core.offline.text")]),
            Self::Trouble(Trouble::Absent) => say(Level::Warn, texts.plain("core.absent.title"), [texts.plain("core.absent.text")]),
            Self::Trouble(Trouble::Refused { by }) => say(Level::Bad, texts.plain("core.refused.title"), [texts.say("core.refused.text", &[("by", by)])]),
            Self::Verdict(verdict) => explain(verdict, about, texts),
        }
    }
}

impl State {
    /// Two moments with the same cause belong together, even if the numbers differ.
    pub fn same_cause(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Verdict(Verdict::Loss { part: a, name: x, .. }), Self::Verdict(Verdict::Loss { part: b, name: y, .. })) => a == b && x == y,
            (Self::Verdict(Verdict::Unsteady { part: a, name: x, .. }), Self::Verdict(Verdict::Unsteady { part: b, name: y, .. })) => a == b && x == y,
            (Self::Verdict(a), Self::Verdict(b)) => std::mem::discriminant(a) == std::mem::discriminant(b),
            (Self::Trouble(a), Self::Trouble(b)) => std::mem::discriminant(a) == std::mem::discriminant(b),
            _ => false,
        }
    }
}

/// Sums up a finished measurement. `worst` is the most important trouble in it, with the number of minutes it took
/// altogether and the time it was last seen.
pub fn look_back(worst: Option<(&Statement, u32, &str)>, sent: u32, loss: f32, texts: &Texts) -> Statement {
    if let Some((worst, minutes, last)) = worst {
        return say(worst.level, worst.title.clone(), [texts.say("core.lookBack.text", &[("n", &minutes), ("last", &last)])]);
    }
    if sent < crate::verdict::ENOUGH {
        return say(Level::Note, texts.plain("core.lookBack.shortTitle"), [texts.plain("core.lookBack.short")]);
    }
    let text = if loss == 0.0 { "core.lookBack.noLoss" } else { "core.lookBack.single" };
    say(Level::Good, texts.plain("core.fine.title"), [texts.plain(text)])
}

fn severity(loss: f32) -> Level {
    if loss >= 5.0 {
        Level::Bad
    } else {
        Level::Warn
    }
}

/// Puts sentences together, leaving out empty ones.
fn say(level: Level, title: String, text: impl IntoIterator<Item = String>) -> Statement {
    let text: Vec<String> = text.into_iter().filter(|part| !part.is_empty()).collect();
    Statement {
        level,
        title,
        text: text.join(" "),
    }
}

fn explain(verdict: &Verdict, about: Subject, texts: &Texts) -> Statement {
    let Subject { host, v6, link } = about;
    let (wireless, vpn) = (link == Link::Wireless, link == Link::Vpn);
    let plain = |key: &str| texts.plain(&format!("core.{key}"));
    let fill = |key: &str, values: &[(&str, &dyn std::fmt::Display)]| texts.say(&format!("core.{key}"), values);
    let advice = || {
        plain(match link {
            Link::Vpn => "advice.vpn",
            Link::Wireless => "advice.wifi",
            Link::Cable => "advice.cable",
        })
    };
    match verdict {
        Verdict::Measuring { left } => say(Level::Wait, plain("measuring.title"), [fill("measuring.text", &[("n", left)])]),
        Verdict::Fine { lost: 0 } => say(Level::Good, plain("fine.title"), [fill("fine.text", &[("host", &host)])]),
        Verdict::Fine { .. } => say(Level::Good, plain("fine.title"), [plain("fine.single")]),
        Verdict::Recovered { loss } => say(Level::Good, plain("recovered.title"), [fill("recovered.text", &[("loss", &texts.percent(*loss))])]),
        Verdict::Silent { until } => {
            let text = until.map_or_else(|| plain("silent.near"), |nr| fill("silent.way", &[("nr", &nr)]));
            say(Level::Note, fill("silent.title", &[("host", &host)]), [text])
        }
        Verdict::Gone { until, name } => {
            let text = match until {
                Some(nr) if name.is_empty() => fill("gone.until", &[("nr", nr)]),
                Some(nr) => fill("gone.untilAt", &[("nr", nr), ("name", name)]),
                None => String::new(),
            };
            say(Level::Bad, fill("gone.title", &[("host", &host)]), [text])
        }
        Verdict::NoRouter if vpn => say(Level::Bad, plain("noVpn.title"), [plain("noVpn.text"), advice()]),
        Verdict::NoRouter => say(Level::Bad, plain("noRouter.title"), [plain(if wireless { "noRouter.wifi" } else { "noRouter.cable" })]),
        Verdict::NoInternet => say(Level::Bad, plain("noInternet.title"), [plain(if vpn { "noInternet.vpn" } else { "noInternet.text" })]),
        Verdict::Loss {
            part,
            name,
            from,
            loss,
            elsewhere,
            better,
        } => {
            let level = severity(*loss);
            let loss = texts.percent(*loss);
            let better = if *better {
                fill("loss.better", &[("version", &if v6 { "IPv4" } else { "IPv6" })])
            } else {
                String::new()
            };
            let named = |key: &str| fill(key, &[("name", name)]);
            let title = match part {
                None => {
                    let place = match elsewhere {
                        Elsewhere::Lossy if vpn => "loss.nearVpn",
                        Elsewhere::Lossy => "loss.near",
                        _ => "loss.unknown",
                    };
                    return say(level, fill("loss.somewhere", &[("loss", &loss)]), [plain(place), better]);
                }
                Some(Part::Home) => {
                    return say(
                        level,
                        plain(if wireless { "loss.wifi" } else { "loss.home" }),
                        [fill("loss.homeText", &[("loss", &loss)]), advice()],
                    )
                }
                Some(Part::Vpn) => return say(level, plain("loss.vpn"), [fill("loss.vpnText", &[("loss", &loss)]), advice()]),
                Some(Part::Provider) if name.is_empty() => plain("loss.ownProvider"),
                Some(Part::Provider) => named("loss.provider"),
                Some(Part::Exchange) => named("loss.exchange"),
                Some(Part::Transit) => named("loss.transit"),
                Some(Part::Target) => plain("loss.target"),
            };
            let from = from.map(|nr| fill("loss.from", &[("loss", &loss), ("nr", &nr)])).unwrap_or_default();
            let fine = plain(match part {
                _ if vpn => "loss.vpnFine",
                Some(Part::Provider) => "loss.homeFine",
                _ => "loss.providerFine",
            });
            let others = match elsewhere {
                Elsewhere::Clean => plain("loss.othersFine"),
                Elsewhere::Lossy => plain("loss.othersLossy"),
                Elsewhere::Unknown => String::new(),
            };
            say(level, title, [from, fine, others, better])
        }
        Verdict::Unsteady { part, name, spread, .. } => {
            let by = format!("{spread:.0}");
            let text = |key: &str| fill(key, &[("by", &by)]);
            match part {
                Some(Part::Vpn) => say(Level::Warn, plain("unsteady.vpn"), [text("unsteady.vpnText"), advice()]),
                Some(Part::Home) => say(
                    Level::Warn,
                    plain(if wireless { "unsteady.wifi" } else { "unsteady.home" }),
                    [text("unsteady.homeText"), advice()],
                ),
                _ if name.is_empty() => say(Level::Warn, plain("unsteady.title"), [text("unsteady.text")]),
                _ => say(Level::Warn, fill("unsteady.from", &[("name", name)]), [text("unsteady.text")]),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::tests::{english, german};

    fn loss(part: Option<Part>, name: &str, from: Option<u8>, elsewhere: Elsewhere, better: bool) -> Verdict {
        Verdict::Loss {
            part,
            name: name.into(),
            from,
            loss: 7.5,
            elsewhere,
            better,
        }
    }

    #[test]
    fn every_verdict_has_words() {
        use Elsewhere::{Clean, Lossy, Unknown};
        let about = Subject {
            host: "example.org",
            v6: false,
            link: Link::Wireless,
        };
        let unsteady = |part, name: &str| Verdict::Unsteady {
            part,
            name: name.into(),
            from: Some(2),
            spread: 80.4,
        };
        for (verdict, title, text) in [
            (Verdict::Measuring { left: 1 }, "Misst noch", "Noch eine Sekunde bis zum Ergebnis."),
            (Verdict::Measuring { left: 12 }, "Misst noch", "Noch 12 Sekunden bis zum Ergebnis."),
            (Verdict::Fine { lost: 0 }, "Alles in Ordnung", "Kein Paketverlust bis example.org."),
            (Verdict::Fine { lost: 2 }, "Alles in Ordnung", "Einzelne Pakete gingen verloren."),
            (
                Verdict::Recovered { loss: 3.21 },
                "Gerade ist alles in Ordnung",
                "Seit dem Start gingen 3,2 % der Pakete verloren",
            ),
            (
                Verdict::Silent { until: Some(5) },
                "example.org antwortet nicht auf Ping",
                "Der Weg dorthin funktioniert bis Station 5.",
            ),
            (Verdict::Silent { until: None }, "example.org antwortet nicht auf Ping", "Vielleicht ist das Gerät aus"),
            (
                Verdict::Gone {
                    until: Some(3),
                    name: "Vodafone".into(),
                },
                "example.org antwortet nicht mehr",
                "Bis Station 3 (Vodafone) kommen die Pakete noch an.",
            ),
            (Verdict::NoRouter, "Dein Router antwortet nicht mehr", "Das WLAN ist weg"),
            (Verdict::NoInternet, "Kein Internet", "Hinter deinem Router"),
            (
                loss(Some(Part::Home), "", Some(1), Unknown, false),
                "Das Problem liegt in deinem WLAN",
                "Schon auf dem Weg zum Router gehen Pakete verloren, insgesamt 7,5 %. Teste es näher",
            ),
            (
                loss(Some(Part::Provider), "Vodafone", Some(3), Lossy, true),
                "Vodafone verliert Pakete",
                "7,5 % Verlust ab Station 3. Dein Heimnetz ist in Ordnung. Andere Ziele sind auch betroffen. Über IPv6 kommt alles an.",
            ),
            (
                loss(Some(Part::Exchange), "DE-CIX Frankfurt", Some(4), Clean, false),
                "Am Internetknoten DE-CIX Frankfurt gehen Pakete verloren",
                "7,5 % Verlust ab Station 4.",
            ),
            (
                loss(Some(Part::Transit), "Arelion", Some(5), Unknown, false),
                "Unterwegs bei Arelion gehen Pakete verloren",
                "7,5 % Verlust ab Station 5. Dein Heimnetz und dein Anbieter sind in Ordnung.",
            ),
            (
                loss(Some(Part::Target), "GitHub", Some(6), Unknown, false),
                "Beim Ziel gehen Pakete verloren",
                "7,5 % Verlust ab Station 6.",
            ),
            (
                loss(None, "", None, Lossy, false),
                "7,5 % der Pakete gehen verloren",
                "Andere Ziele sind auch betroffen, es liegt also eher an deinem Anschluss.",
            ),
            (
                loss(None, "", None, Unknown, false),
                "7,5 % der Pakete gehen verloren",
                "Wo genau, lässt sich noch nicht sagen.",
            ),
            (
                unsteady(Some(Part::Home), ""),
                "Dein WLAN ist unruhig",
                "Schon bis zum Router schwankt die Antwortzeit um 80 ms.",
            ),
            (
                unsteady(Some(Part::Provider), "Vodafone"),
                "Die Antwortzeiten schwanken ab Vodafone",
                "Sie springen um rund 80 ms.",
            ),
        ] {
            let state = State::Verdict(verdict);
            let said = state.explain(about, &german());
            assert_eq!(said.title, title);
            assert!(said.text.starts_with(text), "{}", said.text);
            let other = state.explain(about, &english());
            assert!(other.level == said.level && other.title != said.title && !other.text.is_empty(), "{other:?}");
            assert!(!(said.title + &said.text + &other.title + &other.text).contains(['{', '}']));
        }
    }

    #[test]
    fn behind_a_vpn_nobody_blames_the_own_router() {
        use Elsewhere::{Lossy, Unknown};
        let about = Subject {
            host: "example.org",
            v6: false,
            link: Link::Vpn,
        };
        for (verdict, title, text) in [
            (Verdict::NoRouter, "Der VPN-Server antwortet nicht mehr", "Entweder ist die VPN-Verbindung abgebrochen"),
            (Verdict::NoInternet, "Kein Internet", "Hinter dem VPN-Server kommt nichts mehr an."),
            (
                loss(Some(Part::Vpn), "", Some(1), Unknown, false),
                "Auf dem Weg zum VPN-Server gehen Pakete verloren",
                "Insgesamt sind es 7,5 %. Teste es ohne VPN",
            ),
            (
                loss(Some(Part::Transit), "Northlight", Some(2), Unknown, false),
                "Unterwegs bei Northlight gehen Pakete verloren",
                "7,5 % Verlust ab Station 2. Bis zum VPN-Server ist alles in Ordnung.",
            ),
            (
                loss(None, "", None, Lossy, false),
                "7,5 % der Pakete gehen verloren",
                "Andere Ziele sind auch betroffen, es liegt also eher am VPN",
            ),
            (
                Verdict::Unsteady {
                    part: Some(Part::Vpn),
                    name: String::new(),
                    from: Some(1),
                    spread: 80.4,
                },
                "Die VPN-Verbindung ist unruhig",
                "Schon bis zum VPN-Server schwankt die Antwortzeit um 80 ms.",
            ),
        ] {
            let said = State::Verdict(verdict.clone()).explain(about, &german());
            assert_eq!(said.title, title);
            assert!(said.text.starts_with(text), "{}", said.text);
            let all = [german(), english()].map(|texts| State::Verdict(verdict.clone()).explain(about, &texts).text).join(" ");
            assert!(!all.contains("Router") && !all.contains("router") && !all.contains("Kabel"), "{all}");
        }
        assert_eq!([0, 1, 2].map(|code| Link::from_code(code).code()), [0, 1, 2]);
    }

    #[test]
    fn a_state_survives_being_stored() {
        for state in [
            State::Trouble(Trouble::Refused { by: [192, 0, 2, 1].into() }),
            State::Trouble(Trouble::Offline),
            State::Verdict(Verdict::NoInternet),
            State::Verdict(loss(Some(Part::Provider), "Vodafone", Some(3), Elsewhere::Clean, true)),
        ] {
            let text = serde_json::to_string(&state).unwrap();
            assert_eq!(serde_json::from_str::<State>(&text).unwrap(), state, "{text}");
        }
    }

    #[test]
    fn looks_back_on_a_whole_measurement() {
        let worst = Statement {
            level: Level::Bad,
            title: "Vodafone verliert Pakete".into(),
            text: String::new(),
        };
        let said = look_back(Some((&worst, 12, "20:23")), 3600, 2.0, &german());
        assert_eq!(
            (said.level, said.title.as_str(), said.text.as_str()),
            (Level::Bad, "Vodafone verliert Pakete", "Insgesamt 12 Minuten lang, zuletzt um 20:23 Uhr.")
        );
        assert_eq!(look_back(None, 10, 0.0, &german()).title, "Zu kurz für ein Ergebnis");
        assert_eq!(look_back(None, 100, 1.0, &english()).text, "Only single packets got lost.");

        let loss = |name: &str, loss| {
            State::Verdict(Verdict::Loss {
                part: Some(Part::Provider),
                name: name.into(),
                from: None,
                loss,
                elsewhere: Elsewhere::Clean,
                better: false,
            })
        };
        assert!(loss("A", 3.0).same_cause(&loss("A", 9.0)) && !loss("A", 3.0).same_cause(&loss("B", 3.0)));
        assert!(!State::Trouble(Trouble::Offline).same_cause(&State::Verdict(Verdict::NoInternet)));
    }
}
