//! Says in one sentence what is wrong, and where.
//!
//! The rules:
//! 1. Only loss that reaches the target counts. A station that loses packets while everything behind it arrives merely
//!    answers rarely.
//! 2. To blame is the first station from which on the loss stays until the target.
//! 3. A second measurement to a well-known server confirms or refutes that. If they contradict each other, or if there
//!    are too few lost packets to tell the place, the verdict says so instead of guessing.
//! 4. Without enough rounds there is no verdict at all.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::route::Row;

/// The verdict looks back this many rounds, about two minutes. What was before is mentioned but not judged.
pub const WINDOW: u32 = 120;
/// Rounds needed for a verdict.
pub const ENOUGH: u32 = 20;
/// So many lost packets in a row mean "gone", not "unlucky".
const GONE: u32 = 4;
/// Loss worth mentioning at the target: at least this many packets and this share.
const LOSS_PACKETS: u32 = 3;
const LOSS_SHARE: f32 = 0.02;
/// With fewer lost packets the place where the loss begins would be a guess.
const PLACE_PACKETS: u32 = 6;
/// A station belongs to the lossy part if it loses at least this fraction of what the target loses.
const SAME_LOSS: f32 = 0.4;
/// The comparison counts as clean below this fraction.
const CLEAN_LOSS: f32 = 0.25;
/// Response times that vary by this many milliseconds are felt in games and calls.
const UNSTEADY: f32 = 40.0;
const SAME_SPREAD: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Home,
    /// The other end of a tunnel. What lies between here and there stays hidden.
    Vpn,
    Provider,
    /// Where networks meet, such as DE-CIX.
    Exchange,
    /// Any other network in between.
    Transit,
    Target,
}

/// What is known about a station before looking at its numbers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot<'a> {
    pub ip: Option<IpAddr>,
    pub target: bool,
    /// The first station of a route that leaves the own network.
    pub gateway: bool,
    pub network: &'a str,
    pub exchange: bool,
}

/// The latest rounds of one station.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Recent {
    pub sent: u32,
    pub lost: u32,
    /// Lost packets in a row up to now.
    pub gone: u32,
    pub median: f32,
    /// Range of response times without the best and the worst tenth.
    pub spread: f32,
}

impl Recent {
    /// `samples` from the oldest to the newest: milliseconds, or `None` for a lost packet.
    pub fn of(samples: impl DoubleEndedIterator<Item = Option<f32>> + Clone) -> Self {
        let mut times: Vec<f32> = samples.clone().flatten().collect();
        times.sort_unstable_by(f32::total_cmp);
        let at = |share: f32| times.get(((times.len() as f32 - 1.0) * share).round() as usize).copied().unwrap_or(0.0);
        let sent = samples.clone().count() as u32;
        Self {
            sent,
            lost: sent - times.len() as u32,
            gone: samples.rev().take_while(Option::is_none).count() as u32,
            median: at(0.5),
            spread: at(0.9) - at(0.1),
        }
    }

    fn loss(&self) -> f32 {
        if self.sent == 0 {
            0.0
        } else {
            self.lost as f32 / self.sent as f32
        }
    }

    fn answers(&self) -> bool {
        self.sent > self.lost && self.gone < GONE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Elsewhere {
    Unknown,
    /// The comparison loses packets too.
    Lossy,
    Clean,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Verdict {
    Measuring {
        left: u32,
    },
    /// `lost`: single packets that do not matter.
    Fine {
        lost: u32,
    },
    /// Good now, but not since the beginning. `loss` in percent.
    Recovered {
        loss: f32,
    },
    /// Never answered, although the way there works up to station `until`.
    Silent {
        until: Option<u8>,
    },
    /// Answered before and is gone.
    Gone {
        until: Option<u8>,
        name: String,
    },
    NoRouter,
    NoInternet,
    /// `part` is `None` if the place cannot be told. `better`: the other version of IP loses nothing.
    Loss {
        part: Option<Part>,
        name: String,
        from: Option<u8>,
        loss: f32,
        elsewhere: Elsewhere,
        better: bool,
    },
    Unsteady {
        part: Option<Part>,
        name: String,
        from: Option<u8>,
        spread: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    /// Loses packets that are really missing at the target.
    Hit,
    /// Loses answers, but forwards everything.
    Harmless,
}

/// Everything the verdict is based on. The first three have one entry per row of the table.
pub struct Findings<'a> {
    pub rows: &'a [Row],
    pub recent: &'a [Recent],
    pub places: &'a [(Option<Part>, String)],
    /// The well-known server. `None` if it was not asked or has never answered.
    pub reference: Option<Recent>,
    /// The same target over the other version of IP.
    pub other: Option<Recent>,
    /// The target is in the own network, so the internet does not matter.
    pub local: bool,
}

fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.octets()[..2] == [192, 168] || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(ip) => ip.is_unicast_link_local() || ip.is_unique_local() || ip.is_loopback(),
    }
}

/// Divides a route into home, provider, networks in between and target. Through a tunnel neither the own router nor the
/// provider can be seen: the route begins at the server of the VPN.
pub fn places(spots: &[Spot], vpn: bool) -> Vec<(Option<Part>, String)> {
    let (near, home, provider) = if vpn {
        (Part::Vpn, usize::from(spots.first().is_some_and(|spot| !spot.target)), "")
    } else {
        let home = spots.iter().take_while(|spot| spot.gateway || spot.ip.is_some_and(private)).count();
        let provider = spots[home..].iter().find(|spot| !spot.network.is_empty() && !spot.exchange);
        (Part::Home, home, provider.map_or("", |spot| spot.network))
    };
    let target = spots.last().map_or("", |spot| spot.network);
    let mut places: Vec<(Option<Part>, String)> = Vec::with_capacity(spots.len());
    for (i, spot) in spots.iter().enumerate() {
        let place = if i < home {
            (Some(near), String::new())
        } else if spot.target {
            (Some(Part::Target), spot.network.to_string())
        } else if spot.ip.is_none() {
            (None, String::new())
        } else if spot.exchange {
            (Some(Part::Exchange), spot.network.to_string())
        } else if spot.network.is_empty() {
            // Unannounced address, mostly inside the network before it.
            let before = places[home..].iter().rev().find(|(part, _)| part.is_some_and(|part| part != Part::Exchange));
            before.cloned().unwrap_or_else(|| {
                if provider.is_empty() {
                    (None, String::new())
                } else {
                    (Some(Part::Provider), provider.to_string())
                }
            })
        } else {
            let part = if spot.network == provider {
                Part::Provider
            } else if spot.network == target {
                Part::Target
            } else {
                Part::Transit
            };
            (Some(part), spot.network.to_string())
        };
        places.push(place);
    }
    places
}

pub fn judge(findings: &Findings) -> (Verdict, Vec<Option<Mark>>) {
    let Findings { rows, recent, places, .. } = *findings;
    let mut marks = vec![None; rows.len()];
    let (Some(row), Some(target)) = (rows.last(), recent.last()) else {
        return (Verdict::Measuring { left: ENOUGH }, marks);
    };
    let last = rows.len() - 1;

    if target.sent >= GONE && !target.answers() {
        return (gone(findings, row, last), marks);
    }
    if target.sent < ENOUGH {
        return (Verdict::Measuring { left: ENOUGH - target.sent }, marks);
    }

    let loss = target.loss();
    let lossy = target.lost >= LOSS_PACKETS && loss >= LOSS_SHARE;
    let mut from = last;
    if lossy {
        from = begin(rows, recent, |station| station.loss() >= SAME_LOSS * loss && station.lost >= 2);
    }
    for (i, station) in recent.iter().enumerate().take(last) {
        if lossy && i >= from && rows[i].received > 0 {
            marks[i] = Some(Mark::Hit);
        } else if rows[i].received > 0 && station.lost >= LOSS_PACKETS && station.loss() >= 0.05 {
            marks[i] = Some(Mark::Harmless);
        }
    }

    let place = |from: usize| (places[from].0, places[from].1.clone(), rows[from].nr);
    let verdict = if lossy {
        marks[last] = Some(Mark::Hit);
        let compare = |recent: Option<Recent>| match recent {
            Some(r) if r.sent < ENOUGH => Elsewhere::Unknown,
            Some(r) if r.lost >= LOSS_PACKETS && r.loss() >= SAME_LOSS * loss => Elsewhere::Lossy,
            Some(r) if r.loss() < CLEAN_LOSS * loss => Elsewhere::Clean,
            _ => Elsewhere::Unknown,
        };
        let elsewhere = compare(findings.reference);
        let (mut part, mut name, mut nr) = place(from);
        // If everything loses packets, the cause is on the common part of both routes, not far away.
        let contradiction = elsewhere == Elsewhere::Lossy && !matches!(part, Some(Part::Home | Part::Vpn | Part::Provider));
        // The router answers directly, so its loss is certain even with few packets.
        if contradiction || (target.lost < PLACE_PACKETS && !matches!(part, Some(Part::Home | Part::Vpn))) {
            (part, name, nr) = (None, String::new(), None);
            marks[..last].iter_mut().for_each(|mark| *mark = mark.filter(|mark| *mark != Mark::Hit));
        }
        Verdict::Loss {
            part,
            name,
            from: nr,
            loss: loss * 100.0,
            elsewhere,
            better: compare(findings.other) == Elsewhere::Clean,
        }
    } else if target.spread >= UNSTEADY && target.spread >= target.median {
        let from = begin(rows, recent, |station| station.spread >= SAME_SPREAD * target.spread);
        let (part, name, nr) = place(from);
        Verdict::Unsteady {
            part,
            name,
            from: nr,
            spread: target.spread,
        }
    } else if row.loss >= 1.0 && row.sent - row.received >= LOSS_PACKETS + target.lost {
        Verdict::Recovered { loss: row.loss }
    } else {
        Verdict::Fine { lost: target.lost }
    };
    (verdict, marks)
}

/// The first row from which on a problem stays until the target. Stations that never answer say nothing either way.
fn begin(rows: &[Row], recent: &[Recent], affected: impl Fn(&Recent) -> bool) -> usize {
    let last = rows.len() - 1;
    let mut from = last;
    for i in (0..last).rev().filter(|&i| rows[i].received > 0 && recent[i].sent >= ENOUGH / 2) {
        if !affected(&recent[i]) {
            break;
        }
        from = i;
    }
    from
}

/// The target does not answer (any more). How far does the way still work?
fn gone(findings: &Findings, target: &Row, last: usize) -> Verdict {
    let Findings {
        rows, recent, places, reference, ..
    } = *findings;
    let alive = |i: &usize| rows[*i].received > 0 && recent[*i].answers();
    let home = |i: usize| matches!(places[i].0, Some(Part::Home | Part::Vpn));
    let reached = (0..last).rev().find(alive);
    let until = reached.and_then(|i| rows[i].nr);
    let outside = reference.is_some_and(|r| r.answers()) || (0..last).any(|i| !home(i) && alive(&i));
    if !findings.local && !outside {
        let router = (0..last).find(|&i| home(i) && rows[i].received > 0);
        return if router.is_some_and(|i| !alive(&i)) { Verdict::NoRouter } else { Verdict::NoInternet };
    }
    if target.received == 0 {
        Verdict::Silent { until }
    } else {
        Verdict::Gone {
            until,
            name: reached.map(|i| places[i].1.clone()).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::{Answer, Outcome, Probe, Route};

    const NETWORKS: [&str; 6] = ["", "Vodafone", "Vodafone", "DE-CIX Frankfurt", "GitHub", "GitHub"];

    fn ip(n: usize) -> IpAddr {
        if n == 0 {
            [192, 168, 178, 1].into()
        } else {
            [203, 0, 113, n as u8].into()
        }
    }

    /// What happens to the packet of a round at each of the six stations: `None` for lost.
    type Script<'a> = &'a dyn Fn(u32, usize) -> Option<f32>;

    fn play(rounds: std::ops::RangeInclusive<u32>, route: &mut Route, script: Script) {
        for n in rounds {
            let (round, probes) = route.begin_round();
            for probe in probes {
                let (station, answer) = match probe {
                    Probe::Near(_) => (0, Answer::Target),
                    Probe::Station(ttl) if ttl < 6 => (usize::from(ttl) - 1, Answer::Passing),
                    _ => (5, Answer::Target),
                };
                route.record(
                    round,
                    probe,
                    script(n, station).map_or(Outcome::Lost, |ms| Outcome::Reply { from: ip(station), ms, answer }),
                );
            }
        }
    }

    fn verdict(route: &Route, reference: Option<Recent>) -> (Verdict, Vec<Option<Mark>>) {
        let rows = route.view(0).rows;
        let spots: Vec<Spot> = rows
            .iter()
            .enumerate()
            .map(|(i, row)| Spot {
                ip: row.ip,
                target: row.target,
                gateway: i == 0,
                network: NETWORKS[if row.target { 5 } else { i }],
                exchange: i == 3 && !row.target,
            })
            .collect();
        judge(&Findings {
            rows: &rows,
            recent: &route.recent(WINDOW),
            places: &places(&spots, false),
            reference,
            other: None,
            local: false,
        })
    }

    fn after(rounds: u32, script: Script) -> (Verdict, Vec<Option<Mark>>) {
        let mut route = Route::new(None, None);
        play(1..=rounds, &mut route, script);
        verdict(&route, None)
    }

    const CLEAN: Option<Recent> = Some(Recent {
        sent: 100,
        lost: 0,
        gone: 0,
        median: 15.0,
        spread: 3.0,
    });
    const LOSSY: Option<Recent> = Some(Recent {
        sent: 100,
        lost: 12,
        gone: 0,
        median: 15.0,
        spread: 3.0,
    });

    fn ms(station: usize) -> Option<f32> {
        Some(1.0 + station as f32 * 4.0)
    }

    #[test]
    fn divides_the_route_into_parts() {
        let spots: Vec<Spot> = [
            (Some("192.168.178.1"), "", false),
            (Some("203.0.113.1"), "Vodafone", false),
            (Some("10.4.0.1"), "", false),
            (None, "", false),
            (Some("80.81.196.80"), "DE-CIX Frankfurt", true),
            (Some("203.0.113.5"), "Arelion", false),
            (Some("203.0.113.6"), "GitHub", false),
            (Some("203.0.113.7"), "GitHub", false),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (ip, network, exchange))| Spot {
            ip: ip.map(|ip| ip.parse().unwrap()),
            target: i == 7,
            gateway: i == 0,
            network,
            exchange,
        })
        .collect();
        let parts: Vec<Option<Part>> = places(&spots, false).into_iter().map(|(part, _)| part).collect();
        assert_eq!(
            parts,
            [
                Some(Part::Home),
                Some(Part::Provider),
                Some(Part::Provider),
                None,
                Some(Part::Exchange),
                Some(Part::Transit),
                Some(Part::Target),
                Some(Part::Target)
            ]
        );
        assert_eq!(places(&spots, false)[2].1, "Vodafone", "an unannounced address belongs to the network before it");
    }

    #[test]
    fn through_a_tunnel_the_route_begins_at_the_vpn() {
        let spot = |ip: &str, network, target| Spot {
            ip: Some(ip.parse().unwrap()),
            target,
            gateway: ip == "10.64.0.1",
            network,
            exchange: false,
        };
        let spots = [
            spot("10.64.0.1", "", false),
            spot("203.0.113.1", "Hoster", false),
            spot("203.0.113.2", "GitHub", false),
            spot("203.0.113.3", "GitHub", true),
        ];
        let parts: Vec<Option<Part>> = places(&spots, true).into_iter().map(|(part, _)| part).collect();
        assert_eq!(
            parts,
            [Some(Part::Vpn), Some(Part::Transit), Some(Part::Target), Some(Part::Target)],
            "the hoster is nobody's provider"
        );
        assert_eq!(places(&spots[3..], true)[0].0, Some(Part::Target), "the target can be the other end itself");
    }

    #[test]
    fn waits_until_there_is_enough_to_say() {
        assert_eq!(after(5, &|_, s| ms(s)).0, Verdict::Measuring { left: 15 });
        assert_eq!(after(20, &|_, s| ms(s)).0, Verdict::Fine { lost: 0 });
    }

    #[test]
    fn a_station_that_rarely_answers_is_harmless() {
        let (verdict, marks) = after(100, &|n, s| if s == 2 && n % 4 != 0 { None } else { ms(s) });
        assert_eq!(verdict, Verdict::Fine { lost: 0 });
        assert_eq!(marks, [None, None, Some(Mark::Harmless), None, None, None]);
    }

    #[test]
    fn blames_the_provider_if_the_loss_begins_there() {
        // Every station answers its own packet, so each loses different ones.
        let script: Script = &|n, s| {
            if s >= 2 && (n * 7 + s as u32 * 3) % 10 == 0 {
                None
            } else {
                ms(s)
            }
        };
        let mut route = Route::new(None, None);
        play(1..=100, &mut route, script);
        let (found, marks) = verdict(&route, LOSSY);
        let Verdict::Loss {
            part,
            name,
            from,
            loss,
            elsewhere,
            better,
        } = found
        else {
            panic!("{found:?}")
        };
        assert_eq!(
            (part, name.as_str(), from, elsewhere, better),
            (Some(Part::Provider), "Vodafone", Some(3), Elsewhere::Lossy, false)
        );
        assert!((8.0..12.0).contains(&loss), "{loss}");
        assert_eq!(marks, [None, None, Some(Mark::Hit), Some(Mark::Hit), Some(Mark::Hit), Some(Mark::Hit)]);
        let Verdict::Loss { elsewhere, part, .. } = verdict(&route, CLEAN).0 else { panic!() };
        assert_eq!((elsewhere, part), (Elsewhere::Clean, Some(Part::Provider)), "only this route is affected");
    }

    #[test]
    fn blames_the_own_network_if_the_router_already_loses() {
        let (found, _) = after(100, &|n, s| {
            if (n * 7 + s as u32 * 3) % 20 == 0 {
                None
            } else {
                ms(s)
            }
        });
        assert!(
            matches!(
                found,
                Verdict::Loss {
                    part: Some(Part::Home),
                    from: Some(1),
                    ..
                }
            ),
            "{found:?}"
        );
    }

    #[test]
    fn does_not_guess() {
        // Loss only at the target, but the comparison loses as well: the cause must be nearer.
        let mut route = Route::new(None, None);
        play(1..=100, &mut route, &|n, s| {
            if s == 5 && n % 10 == 0 {
                None
            } else {
                ms(s)
            }
        });
        assert!(matches!(
            verdict(&route, CLEAN).0,
            Verdict::Loss {
                part: Some(Part::Target),
                from: Some(6),
                ..
            }
        ));
        let (found, marks) = verdict(&route, LOSSY);
        assert!(matches!(found, Verdict::Loss { part: None, from: None, .. }), "{found:?}");
        assert_eq!(marks, [None, None, None, None, None, Some(Mark::Hit)]);
        // Three lost packets are loss, but do not tell a place.
        let (found, _) = after(100, &|n, s| {
            if s >= 3 && n % 30 == 0 {
                None
            } else {
                ms(s)
            }
        });
        assert!(matches!(found, Verdict::Loss { part: None, .. }), "{found:?}");
        // Two are nothing.
        assert_eq!(after(100, &|n, s| if s == 5 && n % 45 == 0 { None } else { ms(s) }).0, Verdict::Fine { lost: 2 });
    }

    #[test]
    fn forgets_old_trouble_but_mentions_it() {
        let mut route = Route::new(None, None);
        play(1..=60, &mut route, &|n, s| {
            if s >= 2 && n % 5 == 0 {
                None
            } else {
                ms(s)
            }
        });
        assert!(matches!(verdict(&route, None).0, Verdict::Loss { .. }));
        play(61..=200, &mut route, &|_, s| ms(s));
        let found = verdict(&route, None).0;
        assert!(matches!(found, Verdict::Recovered { loss } if loss > 5.0), "{found:?}");
    }

    #[test]
    fn tells_apart_who_is_gone() {
        // Never answers, everything before does.
        assert_eq!(after(8, &|_, s| if s == 5 { None } else { ms(s) }).0, Verdict::Silent { until: Some(5) });
        let from = |first: usize, reference| {
            let mut route = Route::new(None, None);
            play(1..=30, &mut route, &|_, s| ms(s));
            play(31..=35, &mut route, &|_, s| {
                if s >= first {
                    None
                } else {
                    ms(s)
                }
            });
            verdict(&route, reference).0
        };
        let dead = Some(Recent {
            sent: 35,
            lost: 5,
            gone: 5,
            ..Recent::default()
        });
        assert_eq!(
            from(4, CLEAN),
            Verdict::Gone {
                until: Some(4),
                name: "DE-CIX Frankfurt".into()
            }
        );
        assert_eq!(from(1, dead), Verdict::NoInternet);
        assert_eq!(from(0, dead), Verdict::NoRouter);
        assert_eq!(from(1, CLEAN), Verdict::Gone { until: Some(1), name: "".into() }, "others still work");
    }

    #[test]
    fn finds_where_response_times_begin_to_jump() {
        let (found, _) = after(100, &|n, s| ms(s).map(|ms| if s >= 1 && n % 3 == 0 { ms + 80.0 } else { ms }));
        assert!(
            matches!(found, Verdict::Unsteady { part: Some(Part::Provider), from: Some(2), spread, .. } if spread > 70.0),
            "{found:?}"
        );
    }

    #[test]
    fn a_device_in_the_own_network_needs_no_comparison() {
        let mut route = Route::new(None, None);
        for _ in 0..8 {
            let (round, probes) = route.begin_round();
            probes.into_iter().for_each(|probe| route.record(round, probe, Outcome::Lost));
        }
        let rows = route.view(0).rows;
        let spots = [Spot {
            ip: Some([192, 168, 178, 40].into()),
            target: true,
            ..Spot::default()
        }];
        let found = judge(&Findings {
            rows: &rows,
            recent: &route.recent(WINDOW),
            places: &places(&spots, false),
            reference: None,
            other: None,
            local: true,
        })
        .0;
        assert_eq!(found, Verdict::Silent { until: None });
    }
}
