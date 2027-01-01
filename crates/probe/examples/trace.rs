//! Measures from the command line, for trying out the engine: `cargo run --release --example trace -- github.com 5`

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use glowping_core::Route;
use glowping_probe::{dns, Engine, Job};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let host = args.first().map_or("127.0.0.1", String::as_str);
    let seconds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(5);
    let v6 = args.get(2).is_some_and(|s| s == "6");
    let addresses = dns::resolve(host).expect("name not found");
    let address = addresses.iter().find(|a| a.ip.is_ipv6() == v6).copied().unwrap_or(addresses[0]);
    let path = dns::path_to(address);
    println!("{host} = {}, {path:?}", address.ip);

    let route = Arc::new(Mutex::new(Route::new(path.own, path.gateway)));
    let begun = Instant::now();
    let watched = route.clone();
    let shown = Mutex::new(0usize);
    let engine = Engine::start(move |_| {
        // Report when the table is complete for the first time.
        let view = watched.lock().unwrap().view(0);
        let answered = view.rows.iter().filter(|row| row.ip.is_some()).count();
        let mut shown = shown.lock().unwrap();
        if answered > *shown && view.round <= 2 {
            *shown = answered;
            println!("{:7.1} ms: {answered} stations", begun.elapsed().as_secs_f64() * 1000.0);
        }
    })
    .expect("ICMP not available");
    engine.begin(
        1,
        Job {
            address,
            interface: path.interface,
            interval: Duration::from_secs(1),
            route: route.clone(),
        },
    );
    std::thread::sleep(Duration::from_secs(seconds));
    engine.end(1);

    let view = route.lock().unwrap().view(0);
    println!(
        "{:>3} {:39} {:>6} {:>5} {:>5} {:>7} {:>7} {:>7} {:>7}",
        "nr", "address", "loss", "sent", "recv", "best", "avg", "worst", "jitter"
    );
    for row in &view.rows {
        let ms = |v: Option<f32>| v.map_or("-".into(), |v| format!("{v:.2}"));
        println!(
            "{:>3} {:39} {:5.1}% {:>5} {:>5} {:>7} {:>7} {:>7} {:>7}{}",
            row.nr.map_or("?".into(), |n| n.to_string()),
            row.ip.map_or("-".into(), |ip| ip.to_string()),
            row.loss,
            row.sent,
            row.received,
            ms(row.best),
            ms(row.average),
            ms(row.worst),
            ms(row.jitter),
            if row.others.is_empty() { String::new() } else { format!("  also {:?}", row.others) }
        );
    }
    println!("round {}, trouble {:?}", view.round, view.trouble);
}
