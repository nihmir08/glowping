//! The load test: fills the line first in one direction, then in the other, and keeps pinging meanwhile.
//!
//! The data goes to the servers of Cloudflare that are meant for such tests. It only starts on demand, because it
//! transfers a lot.

use std::{
    net::IpAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

use futures_util::stream;
use glowping_core::Phase;
use reqwest::{header::CONTENT_LENGTH, Body, Client, StatusCode};
use serde::Serialize;
use tokio::time::sleep;

use crate::measure::Measure;

const DOWN: &str = "https://speed.cloudflare.com/__down?bytes=";
const UP: &str = "https://speed.cloudflare.com/__up";
/// A single connection does not fill a fast line.
const CONNECTIONS: usize = 6;
const PIECE: u64 = 50_000_000;
const CHUNK: usize = 64 * 1024;
/// Per direction. Very fast lines are full long before.
const MOST: u64 = 500_000_000;

const IDLE: Duration = Duration::from_secs(4);
const BUSY: Duration = Duration::from_secs(8);
/// At the beginning connections are still getting faster.
const WARMUP: Duration = Duration::from_millis(1500);
/// Afterwards what is still on its way has to arrive.
const REST: Duration = Duration::from_millis(1500);
const PING: Duration = Duration::from_millis(100);
const TICK: Duration = Duration::from_millis(200);

/// Only one test at a time. While it runs, trouble is its own doing.
#[derive(Default)]
pub struct Loading {
    running: AtomicBool,
    stop: AtomicBool,
}

impl Loading {
    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Part {
    Idle,
    Down,
    Up,
}

/// What is new since the last message.
#[derive(Serialize)]
pub struct Step {
    part: Part,
    /// Seconds since the beginning and milliseconds, -1 for a lost packet.
    pings: Vec<(f32, f32)>,
    /// Megabits per second right now.
    speed: Option<f32>,
}

#[derive(Serialize)]
pub struct Loaded {
    pub idle: Phase,
    pub down: Phase,
    pub up: Phase,
}

fn megabits(bytes: u64, time: Duration) -> f32 {
    (bytes as f64 * 8.0 / 1e6 / time.as_secs_f64().max(0.001)) as f32
}

async fn download(client: Client, moved: Arc<AtomicU64>, loading: Arc<Loading>) -> Result<(), StatusCode> {
    while !loading.stopped() {
        let Ok(mut answer) = client.get(format!("{DOWN}{PIECE}")).send().await else {
            return Ok(());
        };
        if !answer.status().is_success() {
            return Err(answer.status());
        }
        while let Ok(Some(data)) = answer.chunk().await {
            moved.fetch_add(data.len() as u64, Ordering::Relaxed);
        }
    }
    Ok(())
}

async fn upload(client: Client, moved: Arc<AtomicU64>, loading: Arc<Loading>) -> Result<(), StatusCode> {
    static ZEROS: [u8; CHUNK] = [0; CHUNK];
    while !loading.stopped() {
        let counted = moved.clone();
        let pieces = PIECE / CHUNK as u64;
        // Counted when the network asks for the next piece.
        let data = stream::iter((0..pieces).map(move |_| {
            counted.fetch_add(CHUNK as u64, Ordering::Relaxed);
            Ok::<_, std::io::Error>(&ZEROS[..])
        }));
        let request = client.post(UP).header(CONTENT_LENGTH, pieces * CHUNK as u64).body(Body::wrap_stream(data));
        let Ok(answer) = request.send().await else { return Ok(()) };
        if !answer.status().is_success() {
            return Err(answer.status());
        }
    }
    Ok(())
}

/// Errors are keys that the interface translates.
pub async fn run(measure: &Measure, loading: Arc<Loading>, target: IpAddr, mut tell: impl FnMut(Step)) -> Result<Loaded, &'static str> {
    if loading.running.swap(true, Ordering::Relaxed) {
        return Err("busy");
    }
    loading.stop.store(false, Ordering::Relaxed);
    let pinging = measure.accompany(target, PING);
    let result = phases(&loading, &|from| pinging.results(from), &mut tell).await;
    measure.leave(&pinging);
    loading.running.store(false, Ordering::Relaxed);
    result
}

/// `results` gives all rounds after a given one: number of the round and milliseconds, `None` for lost.
async fn phases(loading: &Arc<Loading>, results: &(dyn Fn(u32) -> Vec<(u32, Option<f32>)> + Sync), tell: &mut impl FnMut(Step)) -> Result<Loaded, &'static str> {
    // Without limits in time, and without HTTP/2, which would squeeze everything into one connection.
    let client = Client::builder().http1_only().connect_timeout(Duration::from_secs(5)).build().map_err(|_| "failed")?;
    let begun = Instant::now();
    let mut told = 0;
    let mut limits = Vec::new();
    let mut speeds = Vec::new();
    for part in [Part::Idle, Part::Down, Part::Up] {
        let moved = Arc::new(AtomicU64::new(0));
        let mut workers = Vec::new();
        for _ in 0..CONNECTIONS {
            let (client, moved, loading) = (client.clone(), moved.clone(), loading.clone());
            match part {
                Part::Idle => break,
                Part::Down => workers.push(tauri::async_runtime::spawn(download(client, moved, loading))),
                Part::Up => workers.push(tauri::async_runtime::spawn(upload(client, moved, loading))),
            }
        }
        let (start, length) = (Instant::now(), if part == Part::Idle { IDLE } else { BUSY });
        let first = round_of(begun);
        let (mut warm, mut before) = (None, (start, 0));
        while start.elapsed() < length {
            sleep(TICK).await;
            if loading.stopped() {
                workers.iter().for_each(|worker| worker.abort());
                return Err("stopped");
            }
            let (now, bytes) = (Instant::now(), moved.load(Ordering::Relaxed));
            if warm.is_none() && start.elapsed() >= WARMUP {
                warm = Some((now, bytes));
            }
            let speed = (part != Part::Idle).then(|| megabits(bytes - before.1, now - before.0));
            before = (now, bytes);
            tell(Step {
                part,
                pings: fresh(results, &mut told),
                speed,
            });
            if bytes >= MOST {
                break;
            }
        }
        let (end, bytes) = before;
        let refused = {
            let mut refused = false;
            for worker in workers {
                if worker.inner().is_finished() {
                    refused |= matches!(worker.await, Ok(Err(_)));
                } else {
                    worker.abort();
                }
            }
            refused
        };
        if part != Part::Idle && bytes == 0 {
            return Err(if refused { "busy" } else { "offline" });
        }
        speeds.push(warm.filter(|_| part != Part::Idle).map(|(since, then)| megabits(bytes - then, end - since)));
        limits.push((first + if part == Part::Idle { 0 } else { (WARMUP.as_millis() / PING.as_millis()) as u32 }, round_of(begun)));
        sleep(REST).await;
        tell(Step {
            part,
            pings: fresh(results, &mut told),
            speed: None,
        });
    }
    // The last packets may still be on their way.
    sleep(REST).await;
    let all = results(0);
    let phase = |n: usize| {
        let (from, to) = limits[n];
        let samples: Vec<Option<f32>> = all.iter().filter(|(round, _)| (from..=to).contains(round)).map(|(_, ms)| *ms).collect();
        Phase::of(&samples, speeds[n])
    };
    Ok(Loaded {
        idle: phase(0),
        down: phase(1),
        up: phase(2),
    })
}

fn round_of(begun: Instant) -> u32 {
    (begun.elapsed().as_millis() / PING.as_millis()) as u32 + 1
}

/// Results that have come in since the last time, in order. One still missing holds back those after it, but not for
/// long: a busy line may delay answers, and the picture should go on.
fn fresh(results: &(dyn Fn(u32) -> Vec<(u32, Option<f32>)> + Sync), told: &mut u32) -> Vec<(f32, f32)> {
    let new = results(*told);
    *told = new.last().map_or(*told, |(round, _)| *round);
    new.into_iter().map(|(round, ms)| (round as f32 * PING.as_secs_f32(), ms.unwrap_or(-1.0))).collect()
}
