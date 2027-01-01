//! One measurement from the history, prepared for the window and for reports.

use glowping_core::{
    wording::{look_back, State},
    Level, Link, Report, Statement, Subject, Texts,
};
use glowping_data::{Entry, History, Minute};
use serde::Serialize;

use crate::{
    measure::{report, Table},
    time,
};

/// Minutes further apart than this do not belong to the same trouble.
const TOGETHER: i64 = 90_000;

#[derive(Serialize)]
pub struct Past {
    entry: Entry,
    #[serde(flatten)]
    table: Table,
    statement: Statement,
    minutes: Vec<Minute>,
    events: Vec<Event>,
}

/// Something was wrong from one minute to another.
#[derive(Serialize)]
struct Event {
    from: i64,
    to: i64,
    statement: Statement,
}

impl Past {
    pub fn load(history: &History, id: i64, texts: &Texts) -> Option<Self> {
        let (entry, detail, minutes) = history.get(id).ok()??;
        let table: Table = serde_json::from_str(&detail).ok()?;
        let events = events(&entry, &minutes, texts);
        let worst = events.iter().max_by_key(|event| (event.statement.level, event.to - event.from));
        let summary = worst.map(|worst| {
            let same = events.iter().filter(|event| event.statement.title == worst.statement.title);
            let took: i64 = same.clone().map(|event| event.to - event.from).sum();
            let last = same.map(|event| event.to).max().unwrap_or(worst.to);
            (&worst.statement, ((took + 30_000) / 60_000).max(1) as u32, time::clock(last))
        });
        let summary = summary.as_ref().map(|(statement, minutes, last)| (*statement, *minutes, last.as_str()));
        let statement = look_back(summary, entry.sent, entry.loss, texts);
        Some(Self {
            entry,
            table,
            statement,
            minutes,
            events,
        })
    }

    pub fn report(self, texts: &Texts) -> Option<Report> {
        Some(report(
            self.entry.host,
            self.entry.ip.parse().ok()?,
            self.entry.began,
            self.entry.ended,
            self.table,
            self.statement,
            texts,
        ))
    }

    pub fn began(&self) -> i64 {
        self.entry.began
    }
}

/// Neighboring minutes with the same cause become one event, described by its worst minute.
fn events(entry: &Entry, minutes: &[Minute], texts: &Texts) -> Vec<Event> {
    let about = Subject {
        host: &entry.host,
        v6: entry.ip.contains(':'),
        link: Link::from_code(entry.link),
    };
    let mut events: Vec<(Event, State, u32)> = Vec::new();
    for (i, minute) in minutes.iter().enumerate() {
        let Ok(state) = serde_json::from_str::<State>(&minute.state) else { continue };
        let statement = state.explain(about, texts);
        if statement.level < Level::Warn {
            continue;
        }
        let to = minutes.get(i + 1).map_or(entry.ended, |next| next.at.min(minute.at + TOGETHER));
        match events.last_mut() {
            Some((event, cause, worst)) if minute.at - event.to < TOGETHER / 3 && cause.same_cause(&state) => {
                event.to = to;
                if minute.lost > *worst {
                    (event.statement, *worst) = (statement, minute.lost);
                }
            }
            _ => events.push((Event { from: minute.at, to, statement }, state, minute.lost)),
        }
    }
    events.into_iter().map(|(event, ..)| event).collect()
}

#[cfg(test)]
mod tests {
    use glowping_core::{verdict::Elsewhere, Part, Verdict};

    use super::*;

    #[test]
    fn joins_minutes_with_the_same_cause() {
        let loss = |name: &str, loss| Verdict::Loss {
            part: Some(Part::Provider),
            name: name.into(),
            from: Some(3),
            loss,
            elsewhere: Elsewhere::Unknown,
            better: false,
        };
        let verdicts = [
            Verdict::Fine { lost: 0 },
            loss("Vodafone", 3.0),
            loss("Vodafone", 9.0),
            loss("Arelion", 4.0),
            Verdict::Fine { lost: 0 },
            loss("Vodafone", 3.0),
        ];
        let minutes: Vec<Minute> = verdicts
            .into_iter()
            .enumerate()
            .map(|(i, verdict)| {
                let lost = if let Verdict::Loss { loss, .. } = verdict { loss as u32 } else { 0 };
                Minute {
                    at: i as i64 * 60_000,
                    sent: 60,
                    lost,
                    average: None,
                    worst: None,
                    state: serde_json::to_string(&State::Verdict(verdict)).unwrap(),
                }
            })
            .collect();
        let entry = Entry {
            id: 1,
            host: "h".into(),
            ip: "203.0.113.1".into(),
            link: 0,
            began: 0,
            ended: 350_000,
            sent: 350,
            loss: 3.0,
            average: None,
            trouble: 4,
        };
        let found: Vec<(i64, i64, String)> = events(&entry, &minutes, &Texts::included("de").unwrap())
            .into_iter()
            .map(|event| (event.from, event.to, event.statement.title))
            .collect();
        let title = |name: &str| format!("{name} verliert Pakete");
        assert_eq!(
            found,
            [
                (60_000, 180_000, title("Vodafone")),
                (180_000, 240_000, title("Arelion")),
                (300_000, 350_000, title("Vodafone"))
            ]
        );
    }
}
