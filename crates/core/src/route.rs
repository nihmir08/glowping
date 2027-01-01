//! The route to one target and everything measured on it.
//!
//! Two kinds of probes are sent. `Probe::Station(ttl)` runs out after `ttl` steps, so the station there answers.
//! `Probe::Target` has a full lifetime and always reaches the target. The target's row uses only the latter:
//! routes of different length often exist side by side, and a probe that merely ran out one step early would
//! otherwise look like loss at the target.
//!
//! The first station, usually the own router, is a special case: while other probes to the same target are running,
//! many home routers forward that connection in hardware and silently swallow the probes that should run out there.
//! Measured with a FRITZ!Box: up to 95 % "loss" although it answers every direct ping. So it is asked directly
//! (`Probe::Near`) as soon as its address is known, and only if it ignores that, with a limited probe again.

use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::{stats::Stats, verdict::Recent};

/// Longest route that is looked at, as in every traceroute.
pub const MAX_TTL: u8 = 30;
/// Rounds kept for the charts: five minutes at one round per second.
pub const HISTORY: usize = 300;
/// While the length of the route is unknown, this many silent stations behind the last answer are still asked.
const LOOKAHEAD: u8 = 3;
/// Every so many rounds: check whether the route has become longer, or look at the full length again.
const EDGE_EVERY: u32 = 5;
const FULL_EVERY: u32 = 10;
/// So many checks in a row must find a longer route before it is believed.
const EDGE_MISSES: u8 = 3;
/// The first station has this many attempts to answer a direct probe.
const NEAR_ATTEMPTS: u8 = 3;
const LOST: f32 = -1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Station(u8),
    /// Directly to the first station.
    Near(IpAddr),
    Target,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// The target itself answered.
    Target,
    /// A station on the way reports that the probe ran out there.
    Passing,
    /// A station reports that it cannot deliver to the target.
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    Reply {
        from: IpAddr,
        ms: f32,
        answer: Answer,
    },
    Lost,
    /// The system did not even send it, e.g. without a network connection.
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Trouble {
    Offline,
    Refused {
        by: IpAddr,
    },
    /// The address belongs to the own network, but nobody there has it.
    Absent,
}

#[derive(Clone)]
struct Station {
    stats: Stats,
    /// Who answered here, with the number of answers. Several entries: the route forks or has changed.
    from: Vec<(IpAddr, u32)>,
    samples: Vec<f32>,
}

impl Station {
    fn new() -> Self {
        Self {
            stats: Stats::default(),
            from: Vec::new(),
            samples: vec![f32::NAN; HISTORY],
        }
    }

    fn reply(&mut self, round: u32, from: IpAddr, ms: f32) {
        self.stats.reply(ms);
        self.samples[round as usize % HISTORY] = ms;
        match self.from.iter_mut().find(|(ip, _)| *ip == from) {
            Some((_, count)) => *count += 1,
            None => self.from.push((from, 1)),
        }
    }

    fn loss(&mut self, round: u32) {
        self.stats.loss();
        self.samples[round as usize % HISTORY] = LOST;
    }

    /// Who answers here most of the time.
    fn usual(&self) -> Option<IpAddr> {
        self.from.iter().rev().max_by_key(|(_, count)| *count).map(|(ip, _)| *ip)
    }

    fn row(&self, nr: Option<u8>, target: bool, rounds: std::ops::RangeInclusive<u32>) -> Row {
        let mut from = self.from.clone();
        from.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        let mut from = from.into_iter().map(|(ip, _)| ip);
        let some = |value: f32| (self.stats.received > 0).then_some(value);
        Row {
            nr,
            target,
            ip: from.next(),
            others: from.collect(),
            sent: self.stats.sent(),
            received: self.stats.received,
            loss: self.stats.loss_percent(),
            best: some(self.stats.best),
            average: self.stats.average(),
            worst: some(self.stats.worst),
            last: self.stats.last,
            jitter: self.stats.jitter(),
            samples: rounds.map(|round| self.samples[round as usize % HISTORY]).map(|ms| (!ms.is_nan()).then_some(ms)).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Position on the route; unknown for a target that no station-limited probe has reached.
    pub nr: Option<u8>,
    pub target: bool,
    pub ip: Option<IpAddr>,
    pub others: Vec<IpAddr>,
    pub sent: u32,
    pub received: u32,
    pub loss: f32,
    pub best: Option<f32>,
    pub average: Option<f32>,
    pub worst: Option<f32>,
    pub last: Option<f32>,
    pub jitter: Option<f32>,
    /// One value per round, starting at `RouteView::first`: milliseconds, -1 for lost, `None` if still open or not asked.
    pub samples: Vec<Option<f32>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RouteView {
    /// Latest round that was started, counting from 1.
    pub round: u32,
    /// Round of the first sample in every row.
    pub first: u32,
    pub rows: Vec<Row>,
    pub trouble: Option<Trouble>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Near {
    /// Direct probes without an answer so far.
    Trying(u8),
    Answers,
    Ignores,
}

pub struct Route {
    /// Address of this computer on the way to the target.
    own: Option<IpAddr>,
    /// The first station, as the system knows it from its routing table.
    gateway: Option<IpAddr>,
    near: Near,
    stations: Vec<Station>,
    target: Station,
    round: u32,
    /// Number of steps after which the target answers.
    length: Option<u8>,
    edge_misses: u8,
    refused: Option<(u8, IpAddr)>,
    target_refused_by: Option<IpAddr>,
    absent: bool,
    offline: bool,
    /// Only the target is asked, not the stations on the way.
    ping: bool,
}

impl Route {
    /// `own` is the address this computer uses towards the target. If it reports itself that the target cannot be
    /// reached, there is nobody on the own network with that address.
    pub fn new(own: Option<IpAddr>, gateway: Option<IpAddr>) -> Self {
        Self {
            own,
            gateway,
            near: Near::Trying(0),
            stations: (0..MAX_TTL).map(|_| Station::new()).collect(),
            target: Station::new(),
            round: 0,
            length: None,
            edge_misses: 0,
            refused: None,
            target_refused_by: None,
            absent: false,
            offline: false,
            ping: false,
        }
    }

    /// Measures only the target, for comparisons.
    pub fn ping() -> Self {
        Self {
            ping: true,
            ..Self::new(None, None)
        }
    }

    /// Starts the next round and says what to send in it.
    pub fn begin_round(&mut self) -> (u32, Vec<Probe>) {
        self.round += 1;
        let slot = self.round as usize % HISTORY;
        for station in self.stations.iter_mut().chain([&mut self.target]) {
            station.samples[slot] = f32::NAN;
        }
        if self.ping {
            return (self.round, vec![Probe::Target]);
        }
        let limit = match (self.length, self.refused) {
            (Some(length), _) if self.round.is_multiple_of(EDGE_EVERY) => length,
            (Some(length), _) => length - 1,
            (None, _) if self.round <= 3 || self.round.is_multiple_of(FULL_EVERY) => MAX_TTL,
            (None, Some((ttl, _))) => ttl,
            (None, None) => (self.last_answering() + LOOKAHEAD).min(MAX_TTL),
        };
        // The first station goes first: a probe to the target right before it could already make the router swallow it.
        let mut probes = Vec::with_capacity(usize::from(limit) + 1);
        if limit > 0 {
            probes.push(self.near_address().map_or(Probe::Station(1), Probe::Near));
        }
        probes.push(Probe::Target);
        probes.extend((2..=limit).map(Probe::Station));
        (self.round, probes)
    }

    /// Whom to ask directly in place of the first station, if that is possible.
    fn near_address(&self) -> Option<IpAddr> {
        let only_target = self.length == Some(1);
        if self.round == 1 || only_target || self.near == Near::Ignores {
            return None;
        }
        self.stations[0].usual().or(self.gateway)
    }

    pub fn record(&mut self, round: u32, probe: Probe, outcome: Outcome) {
        if let Outcome::Reply { .. } = outcome {
            self.offline = false;
        }
        match probe {
            Probe::Target => self.record_target(round, outcome),
            Probe::Station(ttl) => self.record_station(round, ttl, outcome),
            Probe::Near(_) => self.record_near(round, outcome),
        }
    }

    fn record_target(&mut self, round: u32, outcome: Outcome) {
        match outcome {
            Outcome::Reply { from, ms, answer: Answer::Target } => {
                self.target.reply(round, from, ms);
                self.target_refused_by = None;
                self.absent = false;
            }
            Outcome::Reply {
                from, answer: Answer::Refused, ..
            } if self.own == Some(from) => {
                self.target.loss(round);
                self.absent = true;
            }
            Outcome::Reply {
                from, answer: Answer::Refused, ..
            } => {
                self.target.loss(round);
                self.target_refused_by = Some(from);
            }
            // The full lifetime was used up on the way: the packet ran in circles.
            Outcome::Reply { answer: Answer::Passing, .. } | Outcome::Lost => self.target.loss(round),
            Outcome::Failed => {
                self.target.loss(round);
                self.offline = true;
            }
        }
    }

    fn record_near(&mut self, round: u32, outcome: Outcome) {
        match (outcome, self.near) {
            (Outcome::Reply { from, ms, answer: Answer::Target }, _) => {
                self.near = Near::Answers;
                self.stations[0].reply(round, from, ms);
            }
            (Outcome::Failed, _) => {}
            // Has it ever answered directly? Then silence is loss. Otherwise it may just not like being asked.
            (_, Near::Answers) => self.stations[0].loss(round),
            (_, Near::Trying(tries)) if tries + 1 < NEAR_ATTEMPTS => self.near = Near::Trying(tries + 1),
            _ => self.near = Near::Ignores,
        }
    }

    fn record_station(&mut self, round: u32, ttl: u8, outcome: Outcome) {
        let index = usize::from(ttl) - 1;
        match outcome {
            Outcome::Reply { answer: Answer::Target, .. } => {
                self.edge_misses = 0;
                self.refused = None;
                if self.length.is_none_or(|length| ttl < length) {
                    self.length = Some(ttl);
                }
            }
            Outcome::Reply {
                from, answer: Answer::Refused, ..
            } if self.own == Some(from) => self.absent = true,
            Outcome::Reply { from, ms, answer } => {
                self.stations[index].reply(round, from, ms);
                if answer == Answer::Refused {
                    if self.refused.is_none_or(|(known, _)| ttl <= known) {
                        self.refused = Some((ttl, from));
                    }
                } else {
                    if self.refused.is_some_and(|(known, _)| ttl >= known) {
                        self.refused = None;
                    }
                    if self.length.is_some_and(|length| ttl >= length) {
                        self.edge_misses += 1;
                        if self.edge_misses >= EDGE_MISSES {
                            self.edge_misses = 0;
                            self.length = None;
                        }
                    }
                }
            }
            // The first round asks 30 stations at once. Whoever stays silent then may only have been overrun by us,
            // so it does not count.
            Outcome::Lost if round > 1 && self.length.is_none_or(|length| ttl < length) => self.stations[index].loss(round),
            Outcome::Lost | Outcome::Failed => {}
        }
    }

    /// Number of stations in the table, without the target.
    fn shown(&self) -> u8 {
        match (self.length, self.refused) {
            (Some(length), _) => length - 1,
            (None, Some((ttl, _))) => ttl,
            (None, None) => self.last_answering(),
        }
    }

    fn last_answering(&self) -> u8 {
        self.stations.iter().rposition(|station| station.stats.received > 0).map_or(0, |index| index as u8 + 1)
    }

    /// The table as it stands, with the samples from round `from` on.
    pub fn view(&self, from: u32) -> RouteView {
        let first = from.max(1).max((self.round + 1).saturating_sub(HISTORY as u32));
        let mut rows: Vec<Row> = (1..=self.shown())
            .map(|ttl| self.stations[usize::from(ttl) - 1].row(Some(ttl), false, first..=self.round))
            .collect();
        if self.round > 0 {
            rows.push(self.target.row(self.length, true, first..=self.round));
        }
        let trouble = if self.offline {
            Some(Trouble::Offline)
        } else if self.absent {
            Some(Trouble::Absent)
        } else {
            self.target_refused_by.map(|by| Trouble::Refused { by })
        };
        RouteView {
            round: self.round,
            first,
            rows,
            trouble,
        }
    }

    /// The latest rounds of every row in `view`, for the verdict.
    pub fn recent(&self, rounds: u32) -> Vec<Recent> {
        let first = (self.round + 1).saturating_sub(rounds.min(HISTORY as u32)).max(1);
        let look = |station: &Station| {
            let samples: Vec<f32> = (first..=self.round)
                .map(|round| station.samples[round as usize % HISTORY])
                .filter(|ms| !ms.is_nan())
                .collect();
            Recent::of(samples.iter().map(|&ms| (ms != LOST).then_some(ms)))
        };
        let stations = self.stations[..usize::from(self.shown())].iter();
        stations.chain((self.round > 0).then_some(&self.target)).map(look).collect()
    }

    /// The target between two rounds (both included): sent, lost, average and worst.
    pub fn span(&self, from: u32, to: u32) -> (u32, u32, Option<f32>, Option<f32>) {
        let first = from.max((self.round + 1).saturating_sub(HISTORY as u32)).max(1);
        let samples = (first..=to.min(self.round))
            .map(|round| self.target.samples[round as usize % HISTORY])
            .filter(|ms| !ms.is_nan());
        let (mut lost, mut times) = (0, Vec::new());
        samples.for_each(|ms| if ms == LOST { lost += 1 } else { times.push(ms) });
        let received = times.len() as u32;
        let average = (received > 0).then(|| times.iter().sum::<f32>() / received as f32);
        (received + lost, lost, average, times.into_iter().reduce(f32::max))
    }

    /// For how many rounds the target has not answered at all, and for how many it has answered every time.
    pub fn streaks(&self) -> (u32, u32) {
        let past = (1..=self.round).rev().take(HISTORY).map(|round| self.target.samples[round as usize % HISTORY]);
        // What is still on its way counts as missing only if everything before it is.
        let gone = past.clone().take_while(|ms| ms.is_nan() || *ms == LOST).count();
        let clean = past.skip_while(|ms| ms.is_nan()).take_while(|ms| *ms != LOST && !ms.is_nan()).count();
        (gone as u32, clean as u32)
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    /// Average and loss of the target, for the list of recent targets.
    pub fn summary(&self) -> (Option<f32>, f32, u32) {
        (self.target.stats.average(), self.target.stats.loss_percent(), self.target.stats.sent())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: IpAddr = IpAddr::V4(std::net::Ipv4Addr::new(192, 0, 2, 99));

    fn hop(n: u8) -> IpAddr {
        IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, n))
    }

    fn passing(n: u8) -> Outcome {
        Outcome::Reply {
            from: hop(n),
            ms: f32::from(n),
            answer: Answer::Passing,
        }
    }

    fn arrived() -> Outcome {
        Outcome::Reply {
            from: TARGET,
            ms: 20.0,
            answer: Answer::Target,
        }
    }

    /// Plays one round on a route of `length` steps; `special` may replace single answers.
    fn play(route: &mut Route, length: u8, special: impl Fn(Probe) -> Option<Outcome>) -> Vec<Probe> {
        let (round, probes) = route.begin_round();
        for &probe in &probes {
            let usual = match probe {
                Probe::Station(ttl) if ttl < length => passing(ttl),
                Probe::Near(from) => Outcome::Reply {
                    from,
                    ms: 1.0,
                    answer: Answer::Target,
                },
                _ => arrived(),
            };
            route.record(round, probe, special(probe).unwrap_or(usual));
        }
        probes
    }

    fn numbers(view: &RouteView) -> Vec<Option<u8>> {
        view.rows.iter().map(|row| row.nr).collect()
    }

    #[test]
    fn finds_the_route_in_the_first_round_and_then_asks_only_what_is_needed() {
        let mut route = Route::new(None, None);
        assert_eq!(play(&mut route, 4, |_| None).len(), 31);
        let view = route.view(0);
        assert_eq!(numbers(&view), [Some(1), Some(2), Some(3), Some(4)]);
        assert_eq!((view.rows[3].target, view.rows[3].ip), (true, Some(TARGET)));
        assert_eq!(play(&mut route, 4, |_| None), [Probe::Near(hop(1)), Probe::Target, Probe::Station(2), Probe::Station(3)]);
    }

    #[test]
    fn silence_in_the_first_round_is_not_loss() {
        let mut route = Route::new(None, None);
        let silent = |probe| (probe == Probe::Station(2)).then_some(Outcome::Lost);
        play(&mut route, 4, silent);
        assert_eq!((route.view(0).rows[1].sent, route.view(0).rows[1].ip), (0, None));
        play(&mut route, 4, silent);
        let row = &route.view(0).rows[1];
        assert_eq!((row.sent, row.received, row.loss), (1, 0, 100.0));
    }

    #[test]
    fn a_longer_side_route_does_not_count_as_loss_at_the_target() {
        let mut route = Route::new(None, None);
        play(&mut route, 4, |_| None);
        // Every probe limited to four steps now ends at a silent station, but the target itself answers.
        for _ in 0..20 {
            play(&mut route, 4, |probe| (probe == Probe::Station(4)).then_some(Outcome::Lost));
        }
        let view = route.view(0);
        assert_eq!((view.rows.len(), view.rows[3].loss, view.rows[3].sent), (4, 0.0, 21));
    }

    #[test]
    fn notices_a_shorter_and_a_longer_route() {
        let mut route = Route::new(None, None);
        play(&mut route, 6, |_| None);
        play(&mut route, 4, |_| None);
        assert_eq!(route.view(0).rows.len(), 4, "shorter at once");
        for _ in 0..30 {
            play(&mut route, 7, |_| None);
        }
        assert_eq!(route.view(0).rows.len(), 7, "longer after a few checks");
    }

    #[test]
    fn a_silent_target_does_not_blow_up_the_table() {
        let mut route = Route::new(None, None);
        let mute = |probe| match probe {
            Probe::Station(ttl) if ttl < 5 => None,
            Probe::Near(_) => None,
            _ => Some(Outcome::Lost),
        };
        for _ in 0..3 {
            play(&mut route, 9, mute);
        }
        assert_eq!(play(&mut route, 9, mute).len(), 1 + 4 + usize::from(LOOKAHEAD));
        let view = route.view(0);
        assert_eq!(numbers(&view), [Some(1), Some(2), Some(3), Some(4), None]);
        assert_eq!((view.rows[4].loss, view.rows[4].sent), (100.0, 4));
    }

    #[test]
    fn says_who_refuses_and_when_there_is_no_network() {
        let mut route = Route::new(None, None);
        let refused = |probe| match probe {
            Probe::Station(ttl) if ttl < 3 => None,
            Probe::Near(_) => None,
            _ => Some(Outcome::Reply {
                from: hop(3),
                ms: 3.0,
                answer: Answer::Refused,
            }),
        };
        play(&mut route, 9, refused);
        let view = route.view(0);
        assert_eq!(numbers(&view), [Some(1), Some(2), Some(3), None]);
        assert_eq!(view.trouble, Some(Trouble::Refused { by: hop(3) }));

        play(&mut route, 9, |_| Some(Outcome::Failed));
        assert_eq!(route.view(0).trouble, Some(Trouble::Offline));
        play(&mut route, 4, |_| None);
        assert_eq!((route.view(0).trouble, route.view(0).rows.len()), (None, 4));
    }

    #[test]
    fn asks_the_own_router_directly_because_it_swallows_limited_probes() {
        let mut route = Route::new(None, Some(hop(50)));
        let swallowed = |probe| (probe == Probe::Station(1)).then_some(Outcome::Lost);
        for _ in 0..10 {
            play(&mut route, 4, swallowed);
        }
        let row = &route.view(0).rows[0];
        assert_eq!((row.ip, row.sent, row.loss), (Some(hop(50)), 9, 0.0), "known from the routing table");

        // From now on silence is real loss.
        play(&mut route, 4, |probe| matches!(probe, Probe::Near(_)).then_some(Outcome::Lost));
        assert_eq!(route.view(0).rows[0].loss, 10.0);
    }

    #[test]
    fn a_router_that_ignores_direct_probes_is_asked_the_usual_way() {
        let mut route = Route::new(None, None);
        let deaf = |probe| matches!(probe, Probe::Near(_)).then_some(Outcome::Lost);
        for _ in 0..10 {
            play(&mut route, 4, deaf);
        }
        let row = &route.view(0).rows[0];
        // One answer from the first round, none while trying three times, then one per round.
        assert_eq!((row.ip, row.sent, row.loss), (Some(hop(1)), 7, 0.0));
    }

    #[test]
    fn an_unused_address_in_the_own_network_leaves_an_empty_table() {
        let own = hop(77);
        let mut route = Route::new(Some(own), None);
        for _ in 0..3 {
            play(&mut route, 9, |_| {
                Some(Outcome::Reply {
                    from: own,
                    ms: 440.0,
                    answer: Answer::Refused,
                })
            });
        }
        let view = route.view(0);
        assert_eq!((view.rows.len(), view.rows[0].loss, view.trouble), (1, 100.0, Some(Trouble::Absent)));
        play(&mut route, 1, |_| None);
        assert_eq!(route.view(0).trouble, None);
    }

    #[test]
    fn hands_out_only_the_samples_asked_for() {
        let mut route = Route::new(None, None);
        for n in 0..HISTORY as u32 + 20 {
            play(&mut route, 2, |probe| (probe == Probe::Target && n % 2 == 1).then_some(Outcome::Lost));
        }
        let all = route.view(0);
        assert_eq!((all.round, all.first), (320, 21));
        assert_eq!((all.rows[0].samples.len(), all.rows[1].samples.len()), (HISTORY, HISTORY));
        let some = route.view(318);
        assert_eq!((some.first, some.rows[1].samples.clone()), (318, vec![Some(-1.0), Some(20.0), Some(-1.0)]));
        // A round that is still open has no value yet.
        route.begin_round();
        assert_eq!(route.view(321).rows[1].samples, [None]);
    }

    #[test]
    fn sums_up_a_span_of_rounds() {
        let mut route = Route::new(None, None);
        for n in 1..=10 {
            play(&mut route, 2, |probe| (probe == Probe::Target && n > 8).then_some(Outcome::Lost));
        }
        assert_eq!(route.span(1, 5), (5, 0, Some(20.0), Some(20.0)));
        assert_eq!(route.span(6, 99), (5, 2, Some(20.0), Some(20.0)));
        assert_eq!(route.span(11, 20), (0, 0, None, None));
    }

    #[test]
    fn keeps_every_router_that_answered_at_a_station() {
        let mut route = Route::new(None, None);
        for n in 0..5u8 {
            play(&mut route, 4, |probe| (probe == Probe::Station(2) && n == 0).then_some(passing(200)));
        }
        let row = &route.view(0).rows[1];
        assert_eq!((row.ip, row.others.clone()), (Some(hop(2)), vec![hop(200)]));
    }
}
