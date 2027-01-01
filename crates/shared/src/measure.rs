//! Runs measurements and shares what they find: with the window, the history and reports.
//!
//! Answers arrive one by one. A second thread collects them and sends the table on: at once while the route is
//! being discovered, later a few times per second. While the window is minimized, nothing is sent at all.
//! A third thread writes the history once a minute.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    net::IpAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Condvar, Mutex, MutexGuard, PoisonError,
    },
    thread,
    time::Duration,
};

use glowping_core::{
    clean_target, judge, next_step, places,
    verdict::{ENOUGH, WINDOW},
    wording::look_back,
    Findings, Level, Link, Next, Recent, Report, Route, RouteView, Seen, Spot, State, Statement, Station, Subject, Texts, Verdict,
};
use glowping_data::{network_of, Entry, History, Minute, Network};
use glowping_probe::{dns, Engine, Job};
use serde::{Deserialize, Serialize};

use crate::{settings::Settings, time};

pub const INTERVAL: Duration = Duration::from_secs(1);
/// So many rounds may still change after they were sent: answers count for up to three seconds.
const UNSETTLED: u32 = 4;
const PACE_FIRST: Duration = Duration::from_millis(16);
const PACE: Duration = Duration::from_millis(200);
/// Well-known servers to compare with. The first one that is not run by the target itself is used.
const REFERENCES: [(&str, &str); 2] = [("1.1.1.1", "2606:4700:4700::1111"), ("9.9.9.9", "2620:fe::fe")];
/// Rounds in one line of the history.
const MINUTE: u32 = 60;
/// Shorter measurements are not worth remembering.
const WORTH_KEEPING: u32 = 5;
const KEEP_DAYS: i64 = 90;
/// Looking up names takes little room on Windows. Under Linux, libraries of the system take part in it.
const NAME_STACK: usize = if cfg!(windows) { 256 * 1024 } else { 1024 * 1024 };
/// So many missing answers in a row, including those still on their way, are an outage.
const OUTAGE: u32 = 6;

/// The table with everything that is known about its stations.
#[derive(Clone, Serialize, Deserialize)]
pub struct Table {
    #[serde(flatten)]
    pub view: RouteView,
    /// One entry per row.
    pub stations: Vec<Station>,
    pub names: BTreeMap<IpAddr, String>,
}

#[derive(Clone, Serialize)]
pub struct Update {
    #[serde(flatten)]
    pub table: Table,
    pub statement: Statement,
    /// The same target over the other version of IP.
    pub other: Option<Comparison>,
    /// A well-known server.
    pub reference: Option<Comparison>,
    /// What the interface offers to find out more.
    pub next: Option<Next>,
    #[serde(skip)]
    pub state: State,
}

/// A target that is measured on the side, without the stations on the way.
#[derive(Clone, Serialize)]
pub struct Comparison {
    pub name: &'static str,
    pub v6: bool,
    pub average: Option<f32>,
    pub loss: f32,
}

#[derive(Serialize)]
pub struct Started {
    pub id: u64,
    pub host: String,
    pub ip: IpAddr,
    pub v6: bool,
    /// The target can be reached over IPv4 as well as IPv6.
    pub both: bool,
    /// Milliseconds since 1970.
    began: i64,
}

/// Target, average and loss, for the list of recent targets.
pub type Summary = (String, Option<f32>, f32);

type Listener = Arc<dyn Fn(Update) + Send + Sync>;

struct Session {
    host: String,
    ip: IpAddr,
    link: Link,
    /// Is there a router before the target?
    gateway: bool,
    route: Arc<Mutex<Route>>,
    other: Option<Side>,
    reference: Option<Side>,
    listener: Option<Listener>,
    sent: u32,
    began: i64,
    /// Stopped measurements stay until their tab is closed, so that they can still be shared.
    ended: Option<i64>,
    record: Record,
}

/// How far the history has been written.
#[derive(Clone, Copy, Default)]
struct Record {
    id: i64,
    round: u32,
    trouble: u32,
}

/// A target that is measured on the side, by its address only.
pub struct Side {
    id: u64,
    ip: IpAddr,
    route: Arc<Mutex<Route>>,
}

impl Side {
    /// What came back after a round: number of the round and milliseconds, `None` for lost packets.
    pub fn results(&self, after: u32) -> Vec<(u32, Option<f32>)> {
        let view = lock(&self.route).view(after + 1);
        let samples = view.rows.last().map(|row| row.samples.as_slice()).unwrap_or_default();
        samples
            .iter()
            .enumerate()
            .filter_map(|(i, ms)| ms.map(|ms| (view.first + i as u32, (ms >= 0.0).then_some(ms))))
            .collect()
    }

    fn recent(&self, rounds: u32) -> Option<Recent> {
        let route = lock(&self.route);
        route.summary().0.and(route.recent(rounds).pop())
    }

    fn comparison(&self) -> Comparison {
        let (average, loss, _) = lock(&self.route).summary();
        Comparison {
            name: network_of(self.ip).map_or("", |network| network.name),
            v6: self.ip.is_ipv6(),
            average,
            loss,
        }
    }
}

struct Shared {
    settings: Arc<Settings>,
    history: Option<Arc<History>>,
    sessions: Mutex<HashMap<u64, Session>>,
    changed: Mutex<HashSet<u64>>,
    news: Condvar,
    /// `None` while the lookup is running or if there is no name.
    names: Mutex<HashMap<IpAddr, Option<String>>>,
    asleep: AtomicBool,
    /// Only one entry is written at a time: stopping and the regular minute may coincide.
    writing: Mutex<()>,
}

pub struct Measure {
    engine: Engine,
    shared: Arc<Shared>,
    next: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Measure {
    pub fn new(settings: Arc<Settings>, history: Option<Arc<History>>) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            settings,
            history,
            sessions: Mutex::default(),
            changed: Mutex::default(),
            news: Condvar::new(),
            names: Mutex::default(),
            asleep: AtomicBool::new(false),
            writing: Mutex::default(),
        });
        let marks = shared.clone();
        let engine = Engine::start(move |id| marks.mark(id))?;
        let sender = shared.clone();
        thread::Builder::new().name("updates".into()).spawn(move || sender.run())?;
        if shared.history.is_some() {
            let writer = shared.clone();
            thread::Builder::new().name("history".into()).spawn(move || writer.keep_history())?;
        }
        Ok(Self {
            engine,
            shared,
            next: AtomicU64::new(1),
        })
    }

    /// Looks up the target and starts measuring. Blocks while the name is being resolved. Errors are keys that the
    /// interface translates.
    pub fn start(&self, typed: &str, v6: bool, interval: Duration, listener: Option<Listener>) -> Result<Started, &'static str> {
        let host = clean_target(typed).ok_or("input")?;
        let found = dns::resolve(&host).map_err(|_| "name")?;
        let mut ways: Vec<_> = found.into_iter().map(|address| (address, dns::path_to(address))).collect();
        // Without a matching connection an address is of no use, unless there is none at all: then the network is down,
        // and measuring begins as soon as it is back.
        if ways.iter().any(|(_, path)| path.own.is_some()) {
            ways.retain(|(_, path)| path.own.is_some());
        }
        let both = ways.iter().any(|(address, _)| address.ip.is_ipv6()) && ways.iter().any(|(address, _)| address.ip.is_ipv4());
        let (address, path) = ways.iter().find(|(address, _)| address.ip.is_ipv6() == v6).or(ways.first()).copied().ok_or("name")?;

        let other = both.then(|| ways.iter().find(|(other, _)| other.ip.is_ipv6() != address.ip.is_ipv6())).flatten();
        let other = other.map(|(address, path)| self.measure_side(*address, path.interface, interval));
        // Behind a tunnel everything is somewhere else, with or without a router.
        let away = path.gateway.is_some() || path.vpn;
        let reference = (away.then(|| reference_for(address.ip)).flatten()).map(|address| self.measure_side(address, path.interface, interval));

        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let began = time::now();
        let route = Arc::new(Mutex::new(Route::new(path.own.filter(|_| !path.vpn), path.gateway)));
        let session = Session {
            host: host.clone(),
            ip: address.ip,
            link: match path {
                dns::Path { vpn: true, .. } => Link::Vpn,
                dns::Path { wireless: true, .. } => Link::Wireless,
                _ => Link::Cable,
            },
            gateway: path.gateway.is_some(),
            route: route.clone(),
            other,
            reference,
            listener,
            sent: 0,
            began,
            ended: None,
            record: Record::default(),
        };
        lock(&self.shared.sessions).insert(id, session);
        self.engine.begin(
            id,
            Job {
                address,
                interface: path.interface,
                interval,
                route,
            },
        );
        Ok(Started {
            id,
            host,
            ip: address.ip,
            v6: address.ip.is_ipv6(),
            both,
            began,
        })
    }

    fn measure_side(&self, address: dns::Address, interface: u32, interval: Duration) -> Side {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let route = Arc::new(Mutex::new(Route::ping()));
        self.engine.begin(
            id,
            Job {
                address,
                interface,
                interval,
                route: route.clone(),
            },
        );
        Side { id, ip: address.ip, route }
    }

    /// Pings an address in short intervals until `leave`, without showing it anywhere.
    pub fn accompany(&self, ip: IpAddr, interval: Duration) -> Side {
        let address = dns::Address { ip, scope: 0 };
        self.measure_side(address, dns::path_to(address).interface, interval)
    }

    pub fn leave(&self, side: &Side) {
        self.engine.end(side.id);
    }

    /// The target of a running measurement if it answers, otherwise a well-known server.
    pub fn answering(&self, id: Option<u64>) -> IpAddr {
        let sessions = lock(&self.shared.sessions);
        let own = id.and_then(|id| sessions.get(&id)).filter(|session| lock(&session.route).summary().0.is_some());
        own.map_or(IpAddr::from([1, 1, 1, 1]), |session| session.ip)
    }

    /// Ends a measurement but keeps its results. Returns a summary if it got that far and was still running.
    pub fn stop(&self, id: u64) -> Option<Summary> {
        self.engine.end(id);
        let mut sessions = lock(&self.shared.sessions);
        let session = sessions.get_mut(&id).filter(|session| session.ended.is_none())?;
        session.ended = Some(time::now());
        session.other.iter().chain(&session.reference).for_each(|side| self.engine.end(side.id));
        let (average, loss, sent) = lock(&session.route).summary();
        let host = session.host.clone();
        drop(sessions);
        self.shared.write_history(id, true);
        (sent > 0).then_some((host, average, loss))
    }

    /// Ends a measurement and forgets it.
    pub fn close(&self, id: u64) -> Option<Summary> {
        let summary = self.stop(id);
        lock(&self.shared.sessions).remove(&id);
        summary
    }

    pub fn stop_all(&self) -> Vec<Summary> {
        let ids: Vec<u64> = lock(&self.shared.sessions).keys().copied().collect();
        ids.into_iter().filter_map(|id| self.stop(id)).collect()
    }

    /// Everything that is being measured, the oldest first.
    pub fn running(&self) -> Vec<Started> {
        let sessions = lock(&self.shared.sessions);
        let running = sessions.iter().filter(|(_, session)| session.ended.is_none());
        let mut all: Vec<Started> = running
            .map(|(&id, session)| Started {
                id,
                host: session.host.clone(),
                ip: session.ip,
                v6: session.ip.is_ipv6(),
                both: session.other.is_some(),
                began: session.began,
            })
            .collect();
        all.sort_by_key(|started| started.id);
        all
    }

    /// A new window takes over a measurement and gets the whole table. `false` if it is gone meanwhile.
    pub fn attach(&self, id: u64, listener: Listener) -> bool {
        let found = lock(&self.shared.sessions)
            .get_mut(&id)
            .map(|session| (session.listener, session.sent) = (Some(listener), 0));
        self.shared.mark(id);
        found.is_some()
    }

    /// The window is gone. What is running goes on without it, the rest is forgotten. Returns how many go on.
    pub fn detach(&self) -> usize {
        let mut sessions = lock(&self.shared.sessions);
        sessions.retain(|_, session| session.ended.is_none());
        sessions.values_mut().for_each(|session| session.listener = None);
        self.shared.asleep.store(false, Ordering::Relaxed);
        sessions.len()
    }

    /// What the running measurements say, for messages.
    pub fn seen(&self) -> Vec<Seen> {
        let running = self.running();
        running
            .into_iter()
            .filter_map(|Started { id, host, .. }| {
                let route = lock(&self.shared.sessions).get(&id)?.route.clone();
                let (gone, clean) = lock(&route).streaks();
                let seconds = |rounds: u32| i64::from(rounds) * INTERVAL.as_millis() as i64;
                self.look(id).map(|update| Seen {
                    id,
                    host,
                    // Single missing answers are no outage.
                    gone: if gone >= OUTAGE { seconds(gone) } else { 0 },
                    clean: (!matches!(update.state, State::Verdict(Verdict::Unsteady { .. }))).then(|| seconds(clean)),
                    statement: update.statement,
                })
            })
            .collect()
    }

    /// Address and state of a measurement, to compare it with others.
    pub fn state(&self, id: u64) -> Option<(IpAddr, State)> {
        let ip = lock(&self.shared.sessions).get(&id)?.ip;
        Some((ip, self.look(id)?.state))
    }

    /// Whether anyone is looking. What was missed is delivered afterwards.
    pub fn sleep(&self, asleep: bool) {
        if self.shared.asleep.swap(asleep, Ordering::Relaxed) && !asleep {
            let ids: Vec<u64> = lock(&self.shared.sessions).keys().copied().collect();
            ids.into_iter().for_each(|id| self.shared.mark(id));
        }
    }

    /// The whole table as it stands.
    pub fn look(&self, id: u64) -> Option<Update> {
        self.shared.look(id, 0, WINDOW)
    }

    pub fn report(&self, id: u64) -> Option<Report> {
        let Update { table, statement, .. } = self.look(id)?;
        let texts = self.shared.settings.texts();
        // "Still measuring" makes no sense on paper.
        let sent = table.view.rows.last().map_or(0, |row| row.sent);
        let statement = if statement.level == Level::Wait {
            look_back(None, sent, 0.0, &texts)
        } else {
            statement
        };
        let sessions = lock(&self.shared.sessions);
        let session = sessions.get(&id)?;
        let ended = session.ended.unwrap_or_else(time::now);
        Some(report(session.host.clone(), session.ip, session.began, ended, table, statement, &texts))
    }
}

pub fn report(host: String, ip: IpAddr, began: i64, ended: i64, table: Table, statement: Statement, texts: &Texts) -> Report {
    Report {
        host,
        ip,
        began: time::local(began, texts),
        began_utc: time::utc(began),
        seconds: ((ended - began) / 1000).max(0) as u64,
        rows: table.view.rows,
        stations: table.stations,
        names: table.names,
        statement,
    }
}

fn reference_for(target: IpAddr) -> Option<dns::Address> {
    let owner = network_of(target);
    let mut candidates = REFERENCES.iter().filter_map(|(v4, v6)| if target.is_ipv6() { v6 } else { v4 }.parse().ok());
    candidates.find(|&ip| network_of(ip) != owner).map(|ip| dns::Address { ip, scope: 0 })
}

impl Shared {
    fn mark(&self, id: u64) {
        lock(&self.changed).insert(id);
        self.news.notify_one();
    }

    fn run(self: Arc<Self>) {
        loop {
            let changed = {
                let waiting = self
                    .news
                    .wait_while(lock(&self.changed), |changed| changed.is_empty() || self.asleep.load(Ordering::Relaxed));
                std::mem::take(&mut *waiting.unwrap_or_else(PoisonError::into_inner))
            };
            // Side measurements report here as well, but have nothing to show themselves: no pause after them.
            let rounds = changed.into_iter().filter_map(|id| self.send(id));
            let pace = rounds.map(|round| if round <= 2 { PACE_FIRST } else { PACE }).min().unwrap_or_default();
            thread::sleep(pace);
        }
    }

    /// Sends the current state of a measurement and returns its round.
    fn send(self: &Arc<Self>, id: u64) -> Option<u32> {
        let (listener, sent) = {
            let sessions = lock(&self.sessions);
            let session = sessions.get(&id)?;
            (session.listener.clone()?, session.sent)
        };
        let update = self.look(id, sent.saturating_sub(UNSETTLED), WINDOW)?;
        let round = update.table.view.round;
        if let Some(session) = lock(&self.sessions).get_mut(&id) {
            session.sent = round;
        }
        listener(update);
        Some(round)
    }

    /// The table with samples from round `from` on, judged by the latest `window` rounds.
    fn look(self: &Arc<Self>, id: u64, from: u32, window: u32) -> Option<Update> {
        let sessions = lock(&self.sessions);
        let session = sessions.get(&id)?;
        let (view, recent) = {
            let route = lock(&session.route);
            (route.view(from), route.recent(window))
        };
        let recent_of = |side: &Option<Side>| side.as_ref().and_then(|side| side.recent(window));
        let (other_recent, reference_recent) = (recent_of(&session.other), recent_of(&session.reference));
        let [other, reference] = [&session.other, &session.reference].map(|side| side.as_ref().map(Side::comparison));
        let (host, v6, link, gateway) = (session.host.clone(), session.ip.is_ipv6(), session.link, session.gateway);
        let vpn = link == Link::Vpn;
        drop(sessions);

        let networks: Vec<Option<Network>> = view.rows.iter().map(|row| row.ip.and_then(network_of)).collect();
        let spots: Vec<Spot> = (view.rows.iter().zip(&networks).enumerate())
            .map(|(i, (row, network))| Spot {
                ip: row.ip,
                target: row.target,
                gateway: gateway && i == 0 && !row.target,
                network: network.map_or("", |n| n.name),
                exchange: network.is_some_and(|n| n.exchange),
            })
            .collect();
        let places = places(&spots, vpn);
        let findings = Findings {
            rows: &view.rows,
            recent: &recent,
            places: &places,
            reference: reference_recent,
            other: other_recent,
            local: !gateway && !vpn,
        };
        let (verdict, marks) = judge(&findings);
        let stations = (networks.iter().zip(places).zip(marks))
            .map(|((network, (part, _)), mark)| Station {
                part,
                mark,
                network: network.map(|n| n.name).filter(|name| !name.is_empty()).map(Into::into),
                asn: network.map(|n| n.asn).filter(|&asn| asn > 0),
                country: network.map(|n| n.country).filter(|country| !country.is_empty()).map(Into::into),
            })
            .collect();
        let state = view.trouble.map_or(State::Verdict(verdict), State::Trouble);
        let statement = state.explain(Subject { host: &host, v6, link }, &self.settings.texts());
        let addresses: Vec<IpAddr> = view.rows.iter().flat_map(|row| row.ip.into_iter().chain(row.others.iter().copied())).collect();
        let names = self.names_of(id, addresses);
        Some(Update {
            table: Table { view, stations, names },
            statement,
            other,
            reference,
            next: next_step(&state, !gateway && !vpn),
            state,
        })
    }

    /// The names known so far. Unknown addresses are looked up on the side; the table follows when a name is there.
    fn names_of(self: &Arc<Self>, id: u64, addresses: Vec<IpAddr>) -> BTreeMap<IpAddr, String> {
        let mut known = lock(&self.names);
        let mut names = BTreeMap::new();
        for ip in addresses {
            match known.get(&ip) {
                Some(Some(name)) => drop(names.insert(ip, name.clone())),
                Some(None) => {}
                None => {
                    known.insert(ip, None);
                    let shared = self.clone();
                    let lookup = move || {
                        if let Some(name) = dns::name_of(ip) {
                            lock(&shared.names).insert(ip, Some(name));
                            shared.mark(id);
                        }
                    };
                    let _ = thread::Builder::new().name("name".into()).stack_size(NAME_STACK).spawn(lookup);
                }
            }
        }
        names
    }

    fn keep_history(self: Arc<Self>) {
        if let Some(history) = &self.history {
            let _ = history.clear(time::now() - KEEP_DAYS * 86_400_000);
        }
        loop {
            thread::sleep(Duration::from_secs(5));
            let ids: Vec<u64> = lock(&self.sessions).iter().filter(|(_, session)| session.ended.is_none()).map(|(id, _)| *id).collect();
            ids.into_iter().for_each(|id| self.write_history(id, false));
        }
    }

    /// Writes the last full minute, or with `end` whatever has come together since.
    fn write_history(self: &Arc<Self>, id: u64, end: bool) {
        let Some(history) = &self.history else { return };
        let _alone = lock(&self.writing);
        let (record, route) = {
            let sessions = lock(&self.sessions);
            let Some(session) = sessions.get(&id) else { return };
            (session.record, session.route.clone())
        };
        let round = lock(&route).round();
        // The latest rounds may still be waiting for answers.
        if !end && round < record.round + MINUTE + UNSETTLED {
            return;
        }
        let until = if end { round } else { record.round + MINUTE };
        let short = until - record.round < ENOUGH;
        let Some(Update { table, state, statement, .. }) = self.look(id, 0, if short { WINDOW } else { MINUTE }) else {
            return;
        };
        let (sent, lost, average, worst) = lock(&route).span(record.round + 1, until);
        let (total_average, loss, total) = lock(&route).summary();
        if total < WORTH_KEEPING {
            return;
        }

        let mut sessions = lock(&self.sessions);
        let Some(session) = sessions.get_mut(&id) else { return };
        let now = session.ended.unwrap_or_else(time::now);
        let trouble = record.trouble + u32::from(statement.level >= Level::Warn && sent > 0);
        let entry = Entry {
            id: record.id,
            host: session.host.clone(),
            ip: session.ip.to_string(),
            link: session.link.code(),
            began: session.began,
            ended: now,
            sent: total,
            loss,
            average: total_average,
            trouble,
        };
        let state = serde_json::to_string(&state).unwrap_or_default();
        let minute = Minute {
            at: now - i64::from(round - record.round) * INTERVAL.as_millis() as i64,
            sent,
            lost,
            average,
            worst,
            state,
        };
        let detail = serde_json::to_string(&table).unwrap_or_default();
        if let Ok(stored) = history.save(&entry, &detail, (sent > 0).then_some(&minute)) {
            session.record = Record {
                id: stored,
                round: until,
                trouble,
            };
        }
    }
}
