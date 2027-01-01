//! Compares the own measurement with what servers elsewhere see.

use serde::Serialize;

use crate::{
    texts::Texts,
    verdict::{Part, Verdict},
    wording::{Level, State, Statement},
    Trouble,
};

/// One server somewhere in the world that has asked the target as well.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Look {
    /// Two letters.
    pub country: String,
    pub city: String,
    pub network: String,
    /// In percent; `None` as long as there is no result, or if the server could not measure.
    pub loss: Option<f32>,
    pub average: Option<f32>,
}

/// What helps to find out more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Next {
    /// Ask servers elsewhere.
    Outside,
    /// See whether a program answers although pings do not.
    Port,
    /// See whether a busy line is the reason.
    Load,
}

/// `local`: nobody outside can reach the target.
pub fn next_step(state: &State, local: bool) -> Option<Next> {
    match state {
        State::Verdict(Verdict::Silent { .. }) => Some(Next::Port),
        _ if local => None,
        State::Verdict(Verdict::Unsteady { .. } | Verdict::Loss { part: Some(Part::Home), .. }) => Some(Next::Load),
        State::Trouble(Trouble::Refused { .. }) | State::Verdict(Verdict::Gone { .. }) => Some(Next::Outside),
        State::Verdict(Verdict::Loss { part, .. }) if *part != Some(Part::Vpn) => Some(Next::Outside),
        _ => None,
    }
}

/// With sixteen packets a single lost one says nothing.
const LOSSY: f32 = 10.0;

impl Look {
    fn lossy(&self) -> bool {
        self.loss.is_some_and(|loss| loss >= LOSSY)
    }
}

/// `own` is what the own measurement says at the same time.
pub fn judge_outside(looks: &[Look], own: &State, texts: &Texts) -> Statement {
    let usable: Vec<&Look> = looks.iter().filter(|look| look.loss.is_some()).collect();
    let lossy: Vec<&&Look> = usable.iter().filter(|look| look.lossy()).collect();
    let dead = usable.iter().all(|look| look.loss.is_some_and(|loss| loss >= 100.0));
    let silent = matches!(own, State::Verdict(Verdict::Silent { .. }));
    let fine = matches!(own, State::Verdict(Verdict::Fine { .. } | Verdict::Recovered { .. } | Verdict::Measuring { .. }));
    let (all, some) = (usable.len(), lossy.len());
    let say = |level, key: &str, more: &[String]| Statement {
        level,
        title: texts.plain(&format!("core.outside.{key}Title")),
        text: [texts.say(&format!("core.outside.{key}"), &[("some", &if key == "lossy" { some } else { all - some }), ("all", &all)])]
            .iter()
            .chain(more)
            .cloned()
            .collect::<Vec<_>>()
            .join(" "),
    };

    if all == 0 {
        return say(Level::Note, "none", &[]);
    }
    if dead {
        return match (silent, fine) {
            (true, _) => say(Level::Note, "silent", &[]),
            (_, true) => say(Level::Note, "onlyYou", &[]),
            _ => say(Level::Bad, "dead", &[]),
        };
    }
    if some * 2 >= all {
        return say(Level::Warn, "lossy", &[]);
    }
    if silent {
        return say(Level::Warn, "blocked", &[]);
    }
    let places = lossy.iter().map(|look| format!("{} ({})", look.city, look.network)).collect::<Vec<_>>().join(", ");
    let except = if some == 0 {
        None
    } else {
        Some(texts.say("core.outside.except", &[("places", &places)]))
    };
    say(Level::Good, if fine { "fine" } else { "yours" }, except.as_slice())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::tests::{english, german};
    use crate::verdict::Elsewhere;

    fn looks(losses: &[f32]) -> Vec<Look> {
        let look = |loss: &f32| Look {
            country: "DE".into(),
            city: "Nuremberg".into(),
            network: "netcup".into(),
            loss: (*loss >= 0.0).then_some(*loss),
            average: None,
        };
        losses.iter().map(look).collect()
    }

    #[test]
    fn suggests_only_what_can_help() {
        let loss = |part| {
            State::Verdict(Verdict::Loss {
                part,
                name: String::new(),
                from: None,
                loss: 7.0,
                elsewhere: Elsewhere::Clean,
                better: false,
            })
        };
        assert_eq!(next_step(&loss(Some(Part::Provider)), false), Some(Next::Outside));
        assert_eq!(next_step(&loss(None), false), Some(Next::Outside));
        assert_eq!(next_step(&loss(Some(Part::Home)), false), Some(Next::Load), "the own Wi-Fi is nobody else's business");
        assert_eq!(next_step(&loss(Some(Part::Vpn)), false), None);
        assert_eq!(next_step(&loss(Some(Part::Target)), true), None);
        assert_eq!(next_step(&State::Verdict(Verdict::Silent { until: None }), true), Some(Next::Port));
        assert_eq!(next_step(&State::Verdict(Verdict::NoInternet), false), None);
    }

    #[test]
    fn says_whose_problem_it_is() {
        let fine = State::Verdict(Verdict::Fine { lost: 0 });
        let silent = State::Verdict(Verdict::Silent { until: Some(5) });
        let trouble = State::Verdict(Verdict::Loss {
            part: None,
            name: String::new(),
            from: None,
            loss: 7.0,
            elsewhere: Elsewhere::Clean,
            better: false,
        });
        for (losses, own, title, text) in [
            (&[][..], &fine, "Kein Ergebnis", ""),
            (&[-1.0, -1.0], &trouble, "Kein Ergebnis", ""),
            (&[100.0, 100.0], &silent, "Das Ziel antwortet niemandem auf Ping", "nicht an dir"),
            (&[100.0, 100.0], &fine, "Von außen antwortet das Ziel nicht", "Bei dir ist alles in Ordnung"),
            (&[100.0, 100.0, -1.0], &trouble, "Das Ziel ist auch von außen nicht erreichbar", "beim Ziel"),
            (&[20.0, 100.0, 0.0], &trouble, "Auch von außen gehen Pakete verloren", "2 von 3 Orten"),
            (&[0.0, 0.0, 6.25], &silent, "Das Ziel antwortet, nur dir nicht", "Firewall"),
            (
                &[0.0, 0.0, 6.25],
                &trouble,
                "Von außen ist das Ziel in Ordnung",
                "3 von 3 Orten erreichen es ohne Verlust. Das Problem liegt also auf deiner Seite",
            ),
            (
                &[0.0, 0.0, 50.0],
                &trouble,
                "Von außen ist das Ziel in Ordnung",
                "Nur aus Nuremberg (netcup) gehen Pakete verloren.",
            ),
            (&[0.0, 0.0], &fine, "Auch von außen ist alles in Ordnung", "2 von 2 Orten"),
        ] {
            let said = judge_outside(&looks(losses), own, &german());
            assert_eq!(said.title, title, "{losses:?}");
            assert!(said.text.contains(text), "{}", said.text);
            assert_ne!(judge_outside(&looks(losses), own, &english()).text, said.text);
        }
    }
}
