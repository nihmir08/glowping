//! Decides when trouble is worth telling somebody who is not looking.

use std::collections::{HashMap, HashSet};

use crate::{
    texts::Texts,
    wording::{Level, Statement},
};

/// Trouble has to last this long, counted up to the latest lost packet: what is over already is no news.
const LASTING: i64 = 10_000;
/// An outage is over when everything arrives again for this long. The verdict still counts the lost packets then.
const BACK: i64 = 10_000;
/// Loss that comes and goes is over when nothing was lost for this long.
const CLEAN: i64 = 60_000;
/// Anything else is over when the verdict has found nothing for this long.
const CALM: i64 = 30_000;
/// New trouble with the same target is only worth mentioning again after this time; an outage is worth it earlier.
const QUIET: i64 = 600_000;
const QUIET_OUTAGE: i64 = 120_000;
/// Nobody has looked for this long: the computer was asleep. Its network needs a while to come back.
const ASLEEP: i64 = 30_000;
const WAKING: i64 = 30_000;

/// What a running measurement says right now.
#[derive(Clone, Debug)]
pub struct Seen {
    pub id: u64,
    pub host: String,
    pub statement: Statement,
    /// For so many milliseconds not a single answer has come; 0 if one is missing at most now and then.
    pub gone: i64,
    /// For so many milliseconds every answer has come. `None` if the trouble is not about lost packets.
    pub clean: Option<i64>,
}

/// All times are milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    /// Measurements with the same trouble at the same time.
    pub ids: Vec<u64>,
    pub hosts: Vec<String>,
    pub statement: Statement,
    pub since: i64,
    /// `None` as long as it goes on.
    pub until: Option<i64>,
}

struct Trouble {
    host: String,
    statement: Statement,
    since: i64,
    last: i64,
    outage: bool,
    told: bool,
}

#[derive(Default)]
pub struct Watch {
    open: HashMap<u64, Trouble>,
    told: HashMap<u64, i64>,
    looked: i64,
    /// Until then the computer is still waking up.
    waking: i64,
}

impl Watch {
    /// To be called every few seconds with all running measurements.
    pub fn look(&mut self, now: i64, all: &[Seen]) -> Vec<News> {
        let running: HashSet<u64> = all.iter().map(|seen| seen.id).collect();
        self.open.retain(|id, _| running.contains(id));
        self.told.retain(|id, _| running.contains(id));
        if self.looked > 0 && now - self.looked > ASLEEP {
            self.waking = now + WAKING;
        }
        self.looked = now;

        let mut over = Vec::new();
        for seen in all {
            let known = self.open.get(&seen.id);
            let enough = if known.is_some_and(|trouble| trouble.outage) { BACK } else { CLEAN };
            let clean = seen.clean.is_some_and(|clean| clean >= enough);
            if seen.statement.level >= Level::Warn && !clean {
                let fresh = || Trouble {
                    host: seen.host.clone(),
                    statement: seen.statement.clone(),
                    since: now,
                    last: now,
                    outage: false,
                    told: false,
                };
                let trouble = self.open.entry(seen.id).or_insert_with(fresh);
                trouble.last = now;
                if seen.gone > 0 && !trouble.outage && !trouble.told {
                    trouble.since = now - seen.gone;
                }
                trouble.outage |= seen.gone > 0;
                // Until it is told the latest insight counts, afterwards the worst one.
                if !trouble.told || seen.statement.level > trouble.statement.level {
                    trouble.statement = seen.statement.clone();
                }
            } else if let Some(trouble) = known {
                if clean || !trouble.told || now - trouble.last >= CALM {
                    let over_since = seen.clean.filter(|_| trouble.outage).map_or(trouble.last, |clean| now - clean);
                    if let Some(trouble) = self.open.remove(&seen.id).filter(|trouble| trouble.told) {
                        // What is left of it in the verdict is no news.
                        self.told.insert(seen.id, now);
                        over.push((seen.id, Trouble { last: over_since, ..trouble }));
                    }
                }
            }
        }

        let mut news = Vec::new();
        // If the line is dead, all targets are. That is one message, even if the others noticed it a moment later.
        for seen in all {
            let quiet = |trouble: &Trouble| self.told.get(&seen.id).is_some_and(|told| now - told < if trouble.outage { QUIET_OUTAGE } else { QUIET });
            let due = self
                .open
                .get(&seen.id)
                .filter(|trouble| !trouble.told && now - seen.clean.unwrap_or(0) - trouble.since >= LASTING && now >= self.waking);
            let Some(title) = due.filter(|trouble| !quiet(trouble)).map(|trouble| trouble.statement.title.clone()) else {
                continue;
            };
            let same: Vec<u64> = all
                .iter()
                .map(|seen| seen.id)
                .filter(|id| self.open.get(id).is_some_and(|trouble| !trouble.told && trouble.statement.title == title))
                .collect();
            for id in &same {
                self.told.insert(*id, now);
                if let Some(trouble) = self.open.get_mut(id) {
                    trouble.told = true;
                }
            }
            news.extend(sum_up(same.iter().filter_map(|id| Some((*id, self.open.get(id)?))), false));
        }
        while let Some(title) = over.first().map(|(_, trouble)| trouble.statement.title.clone()) {
            let (same, rest): (Vec<_>, Vec<_>) = over.into_iter().partition(|(_, trouble)| trouble.statement.title == title);
            news.extend(sum_up(same.iter().map(|(id, trouble)| (*id, trouble)), true));
            over = rest;
        }
        news
    }
}

fn sum_up<'a>(troubles: impl Iterator<Item = (u64, &'a Trouble)>, over: bool) -> Option<News> {
    troubles.fold(None, |news: Option<News>, (id, trouble)| {
        let mut news = news.unwrap_or_else(|| News {
            ids: Vec::new(),
            hosts: Vec::new(),
            statement: trouble.statement.clone(),
            since: trouble.since,
            until: over.then_some(trouble.last),
        });
        news.ids.push(id);
        news.hosts.push(trouble.host.clone());
        news.since = news.since.min(trouble.since);
        news.until = news.until.map(|until| until.max(trouble.last));
        Some(news)
    })
}

impl News {
    /// Title and text of a message. `clock` writes a point in time as the user reads it.
    pub fn write(&self, texts: &Texts, clock: impl Fn(i64) -> String) -> (String, String) {
        let (hosts, since, title) = (self.hosts.join(", "), clock(self.since), &self.statement.title);
        match self.until.map(clock) {
            None => {
                let begin = texts.say("core.news.since", &[("hosts", &hosts), ("since", &since)]);
                (title.clone(), format!("{begin} {}", self.statement.text).trim_end().into())
            }
            Some(until) => (
                texts.plain("core.news.overTitle"),
                texts.say("core.news.over", &[("hosts", &hosts), ("title", title), ("since", &since), ("until", &until)]),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::tests::german;

    const SECOND: i64 = 1000;

    #[derive(Clone, Copy, PartialEq)]
    enum Now {
        Fine,
        Gone,
        /// Every tenth packet is lost.
        Lossy,
        Unsteady,
    }

    /// Looks every two seconds, with a verdict that remembers lost packets for two minutes, as the real one does.
    fn play(seconds: std::ops::Range<i64>, script: impl Fn(i64, u64) -> Now) -> Vec<(i64, News)> {
        let mut watch = Watch::default();
        let mut all = Vec::new();
        for at in seconds.clone().step_by(2) {
            let seen: Vec<Seen> = (1..=3)
                .map(|id| {
                    let lost = |second: i64| match script(second, id) {
                        Now::Gone => true,
                        Now::Lossy => second % 10 == 0,
                        _ => false,
                    };
                    let begin = seconds.start;
                    let past = (begin..=at).rev().take(120);
                    let (gone, clean) = (past.clone().take_while(|&s| lost(s)).count() as i64, past.clone().take_while(|&s| !lost(s)).count() as i64);
                    let count = past.filter(|&s| lost(s)).count();
                    let (level, title) = match script(at, id) {
                        _ if gone >= 4 => (Level::Bad, "gone"),
                        _ if count >= 3 => (Level::Warn, "loss"),
                        Now::Unsteady => (Level::Warn, "unsteady"),
                        _ => (Level::Good, "fine"),
                    };
                    Seen {
                        id,
                        host: format!("host{id}"),
                        statement: Statement {
                            level,
                            title: title.into(),
                            text: "why".into(),
                        },
                        gone: if gone >= 4 { gone * SECOND } else { 0 },
                        clean: (title != "unsteady").then_some(clean * SECOND),
                    }
                })
                .collect();
            all.extend(watch.look(at * SECOND, &seen).into_iter().map(|news| (at, news)));
        }
        all
    }

    fn short(news: &[(i64, News)]) -> Vec<(i64, &str, i64, Option<i64>)> {
        news.iter()
            .map(|(at, news)| (*at, news.statement.title.as_str(), news.since / SECOND, news.until.map(|until| until / SECOND)))
            .collect()
    }

    #[test]
    fn an_outage_is_told_quickly_and_so_is_its_end() {
        let news = play(0..600, |at, id| if id == 2 && (100..130).contains(&at) { Now::Gone } else { Now::Fine });
        assert_eq!(
            short(&news),
            [(110, "gone", 99, None), (140, "gone", 99, Some(129))],
            "and the packets lost back then are no new trouble"
        );
        assert_eq!(news[1].1.hosts, ["host2"]);
        // The same if it lasts longer than the quiet time.
        let news = play(0..1700, |at, id| if id == 2 && (100..1000).contains(&at) { Now::Gone } else { Now::Fine });
        assert_eq!(news.len(), 2, "{:?}", short(&news));
    }

    #[test]
    fn short_trouble_is_no_news() {
        assert!(play(0..600, |at, _| if at % 200 < 7 { Now::Gone } else { Now::Fine }).is_empty());
    }

    #[test]
    fn a_second_outage_is_told_as_well() {
        let news = play(0..600, |at, id| {
            if id == 1 && ((100..130).contains(&at) || (300..330).contains(&at)) {
                Now::Gone
            } else {
                Now::Fine
            }
        });
        assert_eq!(news.iter().filter(|(_, news)| news.until.is_none()).count(), 2, "{:?}", short(&news));
    }

    #[test]
    fn a_dead_line_is_one_message() {
        // The third target notices it four seconds later.
        let news = play(0..300, |at, id| if (100 + if id == 3 { 4 } else { 0 }..160).contains(&at) { Now::Gone } else { Now::Fine });
        assert_eq!(news.len(), 2, "{:?}", short(&news));
        assert!(news.iter().all(|(_, news)| news.ids == [1, 2, 3]));
    }

    #[test]
    fn different_trouble_is_told_separately() {
        let news = play(0..160, |at, id| match id {
            _ if at < 100 => Now::Fine,
            1 => Now::Unsteady,
            _ => Now::Gone,
        });
        let ids: Vec<&[u64]> = news.iter().map(|(_, news)| &news.ids[..]).collect();
        assert_eq!(ids, [&[1][..], &[2, 3][..]]);
    }

    #[test]
    fn loss_that_comes_and_goes_is_not_told_all_the_time() {
        // Three minutes lossy, three minutes fine, for an hour.
        let news = play(0..3600, |at, id| if id == 1 && at % 360 < 180 { Now::Lossy } else { Now::Fine });
        let begun: Vec<i64> = news.iter().filter(|(_, news)| news.until.is_none()).map(|(at, _)| *at).collect();
        assert!(begun.windows(2).all(|pair| pair[1] - pair[0] >= 600) && begun.len() >= 3, "{begun:?}");
        let ended = news.iter().find(|(_, news)| news.until.is_some()).map(|(at, _)| *at);
        assert!(ended.is_some_and(|at| (230..=245).contains(&at)), "a minute after the last lost packet: {ended:?}");
    }

    #[test]
    fn waking_up_is_no_outage() {
        let mut watch = Watch::default();
        let seen = |gone: i64| {
            [Seen {
                id: 1,
                host: "h".into(),
                statement: Statement {
                    level: if gone > 0 { Level::Bad } else { Level::Good },
                    title: "gone".into(),
                    text: String::new(),
                },
                gone: gone * SECOND,
                clean: Some(0),
            }]
        };
        assert!(watch.look(1000 * SECOND, &seen(0)).is_empty());
        // An hour later the network takes twenty seconds.
        for second in 0..10 {
            assert!(watch.look((4600 + second * 2) * SECOND, &seen(second * 2)).is_empty());
        }
        // But if it does not come back at all, that is worth a message.
        let told: Vec<i64> = (10..30).filter(|second| !watch.look((4600 + second * 2) * SECOND, &seen(second * 2)).is_empty()).collect();
        assert_eq!(told, [15]);
    }

    #[test]
    fn messages_name_targets_and_times() {
        let statement = Statement {
            level: Level::Bad,
            title: "Vodafone verliert Pakete".into(),
            text: "7,5 % Verlust ab Station 3.".into(),
        };
        let mut news = News {
            ids: vec![1, 2],
            hosts: vec!["a.example".into(), "b.example".into()],
            statement,
            since: 5,
            until: None,
        };
        let clock = |at: i64| format!("20:0{at}");
        assert_eq!(
            news.write(&german(), clock),
            (
                "Vodafone verliert Pakete".into(),
                "a.example, b.example, seit 20:05 Uhr. 7,5 % Verlust ab Station 3.".into()
            )
        );
        news.until = Some(9);
        assert_eq!(
            news.write(&german(), clock),
            (
                "Wieder in Ordnung".into(),
                "a.example, b.example: Vodafone verliert Pakete, von 20:05 bis 20:09 Uhr.".into()
            )
        );
    }
}
