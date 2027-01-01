//! One thread that runs all measurements.

use std::{
    collections::VecDeque,
    io,
    net::IpAddr,
    ptr::null,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex, PoisonError,
    },
    thread,
    time::{Duration, Instant},
};

use glowping_core::{Answer, Outcome, Probe, Route};
use windows_sys::Win32::{
    Foundation::HANDLE,
    System::Threading::{
        CreateEventW, CreateWaitableTimerExW, GetCurrentThread, SetEvent, SetThreadPriority, SetWaitableTimer, WaitForMultipleObjectsEx, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
        INFINITE, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS,
    },
};

use crate::{
    dns::Address,
    echo::{self, Echo},
};

/// After this time a probe counts as lost.
const TIMEOUT: Duration = Duration::from_millis(3000);
/// In the first round the probes follow one another this closely: the whole route is there in a blink.
const FIRST_GAP: Duration = Duration::from_millis(1);
/// Later they are spread out, so that they do not get in each other's way.
const GAPS: (Duration, Duration) = (Duration::from_millis(1), Duration::from_millis(20));
/// As soon as the target has answered for the first time, the second round follows this soon.
const SECOND_ROUND: Duration = Duration::from_millis(150);

pub struct Job {
    pub address: Address,
    /// Network interface towards the target; link-local addresses on the way are only valid together with it.
    pub interface: u32,
    pub interval: Duration,
    pub route: Arc<Mutex<Route>>,
}

enum Command {
    Begin(u64, Job),
    End(u64),
    Interval(u64, Duration),
}

/// Handle to the measuring thread. It lives as long as the program: requests on their way still write into their
/// buffers.
pub struct Engine {
    commands: Sender<Command>,
    wake: Event,
}

#[derive(Clone, Copy)]
struct Event(HANDLE);
// SAFETY: Event handles may be used from any thread.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Engine {
    /// Starts the thread. `changed` is called on it with the number of a measurement that has new results.
    pub fn start(changed: impl Fn(u64) + Send + 'static) -> io::Result<Self> {
        let (commands, inbox) = mpsc::channel();
        // SAFETY: An unnamed event without special rights.
        let wake = Event(unsafe { CreateEventW(null(), 0, 0, null()) });
        if wake.0.is_null() {
            return Err(io::Error::last_os_error());
        }
        let (ready, opened) = mpsc::channel();
        thread::Builder::new().name("probes".into()).spawn(move || {
            let wake = wake;
            match Echo::open() {
                Ok(echo) => {
                    let _ = ready.send(Ok(()));
                    run(&echo, wake, &inbox, changed);
                }
                Err(error) => drop(ready.send(Err(error))),
            }
        })?;
        opened.recv().unwrap_or_else(|_| Err(io::ErrorKind::Other.into()))?;
        Ok(Self { commands, wake })
    }

    pub fn begin(&self, id: u64, job: Job) {
        self.tell(Command::Begin(id, job));
    }

    pub fn end(&self, id: u64) {
        self.tell(Command::End(id));
    }

    pub fn set_interval(&self, id: u64, interval: Duration) {
        self.tell(Command::Interval(id, interval));
    }

    fn tell(&self, command: Command) {
        if self.commands.send(command).is_ok() {
            // SAFETY: The event is never closed.
            unsafe { SetEvent(self.wake.0) };
        }
    }
}

struct Measurement {
    id: u64,
    job: Job,
    round: u32,
    next_round: Instant,
    due: VecDeque<(Instant, Probe)>,
}

impl Measurement {
    fn receiver(&self, probe: Probe) -> Address {
        match probe {
            Probe::Near(IpAddr::V6(ip)) if ip.is_unicast_link_local() => Address {
                ip: ip.into(),
                scope: self.job.interface,
            },
            Probe::Near(ip) => Address { ip, scope: 0 },
            Probe::Station(_) | Probe::Target => self.job.address,
        }
    }

    fn begin_round(&mut self, now: Instant) {
        let (round, probes) = lock(&self.job.route).begin_round();
        self.round = round;
        let gap = if round == 1 {
            FIRST_GAP
        } else {
            (self.job.interval / (2 * probes.len() as u32)).clamp(GAPS.0, GAPS.1)
        };
        self.due.extend(probes.into_iter().enumerate().map(|(n, probe)| (now + gap * n as u32, probe)));
        self.next_round += self.job.interval;
        // After standby, do not catch up on what was missed.
        if self.next_round <= now {
            self.next_round = now + self.job.interval;
        }
    }

    fn next_event(&self) -> Instant {
        self.due.front().map_or(self.next_round, |(at, _)| self.next_round.min(*at))
    }
}

fn lock(route: &Mutex<Route>) -> std::sync::MutexGuard<'_, Route> {
    route.lock().unwrap_or_else(PoisonError::into_inner)
}

fn run(echo: &Echo, wake: Event, inbox: &Receiver<Command>, changed: impl Fn(u64)) {
    // SAFETY: Applies to the calling thread. Answers should be timed even if the computer is busy.
    unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let timer = Timer::new();
    let mut running: Vec<Measurement> = Vec::new();
    let mut touched: Vec<u64> = Vec::new();
    loop {
        for command in inbox.try_iter() {
            match command {
                Command::Begin(id, job) => running.push(Measurement {
                    id,
                    job,
                    round: 0,
                    next_round: Instant::now(),
                    due: VecDeque::new(),
                }),
                Command::End(id) => running.retain(|m| m.id != id),
                Command::Interval(id, interval) => {
                    if let Some(m) = running.iter_mut().find(|m| m.id == id) {
                        m.job.interval = interval;
                        m.next_round = m.next_round.min(Instant::now() + interval);
                    }
                }
            }
        }

        echo::take_finished(|request, outcome| {
            // Answers to a measurement that has been stopped meanwhile are dropped here.
            let Some(m) = running.iter_mut().find(|m| m.id == request.owner) else {
                return;
            };
            lock(&m.job.route).record(request.round, request.probe, outcome);
            if m.round == 1 && matches!(outcome, Outcome::Reply { answer: Answer::Target, .. }) {
                m.next_round = m.next_round.min(Instant::now() + SECOND_ROUND);
            }
            touched.push(m.id);
        });

        for m in &mut running {
            let now = Instant::now();
            if m.next_round <= now {
                m.begin_round(now);
                touched.push(m.id);
            }
            while let Some(&(at, probe)) = m.due.front() {
                if at > Instant::now() {
                    break;
                }
                m.due.pop_front();
                if let Err(outcome) = echo.send(m.id, m.round, probe, m.receiver(probe), TIMEOUT.as_millis() as u32) {
                    lock(&m.job.route).record(m.round, probe, outcome);
                    touched.push(m.id);
                }
            }
        }

        touched.sort_unstable();
        touched.dedup();
        touched.drain(..).for_each(&changed);

        timer.wait(wake, running.iter().map(Measurement::next_event).min());
    }
}

/// Waiting with a precision of about a millisecond, without raising the timer frequency of the whole system.
struct Timer(HANDLE);

impl Timer {
    fn new() -> Self {
        // SAFETY: An unnamed timer without special rights. Older versions of Windows 10 do not know the precise kind.
        unsafe {
            let precise = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
            Self(if precise.is_null() {
                CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS)
            } else {
                precise
            })
        }
    }

    /// Returns at `until`, on a command or after an answer, whichever comes first.
    fn wait(&self, wake: Event, until: Option<Instant>) {
        let count = match until {
            Some(until) => {
                // Negative: relative to now, in steps of 100 nanoseconds. Zero would mean "immediately", which is fine.
                let due = -((until.saturating_duration_since(Instant::now()).as_nanos() / 100) as i64);
                // SAFETY: The timer is valid and `due` outlives the call.
                unsafe { SetWaitableTimer(self.0, &due, 0, None, null(), 0) };
                2
            }
            None => 1,
        };
        let handles = [wake.0, self.0];
        // SAFETY: `count` is at most the length of `handles`. The wait is alertable, so finished requests report in here.
        unsafe { WaitForMultipleObjectsEx(count, handles.as_ptr(), 0, INFINITE, 1) };
    }
}
