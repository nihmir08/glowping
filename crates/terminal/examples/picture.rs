//! Prints the live table with made-up results, for the picture in the README (`scripts/readme-terminal.mjs`).

use std::{collections::BTreeMap, net::IpAddr};

use glowping_core::{Level, Mark, RouteView, Row, State, Statement, Station, Texts, Verdict};
use glowping_shared::measure::{Comparison, Table, Update};
use glowping_terminal::draw::{draw, Look, Scene};

const HOPS: [(&str, &str, f32); 8] = [
    ("router.home", "", 0.9),
    ("hh-access-4.bluewave.example", "Bluewave", 7.8),
    ("core1.ham.bluewave.example", "Bluewave", 8.6),
    ("core2.fra.bluewave.example", "Bluewave", 15.9),
    ("peering.fra.example", "DE-CIX Frankfurt", 16.4),
    ("ae7.ams2.northlight.example", "Northlight", 22.7),
    ("ae1.nyc4.northlight.example", "Northlight", 91.8),
    ("play.example.net", "Example Cloud", 98.3),
];

fn main() {
    let address = |i: usize| IpAddr::from(if i == 0 { [192, 168, 1, 1] } else { [203, 0, 113, i as u8 * 7 + 2] });
    let row = |i: usize| {
        let sample = |n: usize| {
            let outlier = if (n * 13 + i).is_multiple_of(41) { 7.0 } else { 0.0 };
            let lost = i >= 2 && n % 23 == 4;
            if lost {
                -1.0
            } else {
                HOPS[i].2 + ((n * 37 + i * 11) % 17) as f32 / 9.0 + outlier
            }
        };
        let samples: Vec<f32> = (0..300).map(sample).collect();
        let good: Vec<f32> = samples.iter().copied().filter(|ms| *ms >= 0.0).collect();
        Row {
            nr: Some(i as u8 + 1),
            target: i == HOPS.len() - 1,
            ip: Some(address(i)),
            others: Vec::new(),
            sent: 300,
            received: good.len() as u32,
            loss: (300 - good.len()) as f32 / 3.0,
            best: good.iter().copied().reduce(f32::min),
            average: Some(good.iter().sum::<f32>() / good.len() as f32),
            worst: good.iter().copied().reduce(f32::max),
            last: good.last().copied(),
            jitter: Some(0.8),
            samples: samples.into_iter().map(Some).collect(),
        }
    };
    let station = |i: usize| Station {
        mark: (i >= 2).then_some(Mark::Hit),
        network: (!HOPS[i].1.is_empty()).then(|| HOPS[i].1.into()),
        ..Station::default()
    };
    let side = |name, v6, average| {
        Some(Comparison {
            name,
            v6,
            average: Some(average),
            loss: 0.0,
        })
    };
    let update = Update {
        table: Table {
            view: RouteView {
                round: 300,
                first: 1,
                rows: (0..HOPS.len()).map(row).collect(),
                trouble: None,
            },
            stations: (0..HOPS.len()).map(station).collect(),
            names: (0..HOPS.len()).map(|i| (address(i), HOPS[i].0.to_string())).collect::<BTreeMap<_, _>>(),
        },
        statement: Statement {
            level: Level::Bad,
            title: "Bluewave is losing packets".into(),
            text: "4.3% loss from station 3 on. Your home network is fine. You reach other targets without loss.".into(),
        },
        other: side("", true, 97.1),
        reference: side("Cloudflare", false, 17.2),
        next: None,
        state: State::Verdict(Verdict::Silent { until: None }),
    };
    let scene = Scene {
        host: "play.example.net",
        ip: address(7),
        seconds: 300,
        update: &update,
        numeric: false,
        other: Some(6),
        keys: true,
    };
    let look = Look { colors: true, simple: false };
    if let Some(texts) = Texts::included("en") {
        println!("{}", draw(&scene, 134, 40, look, &texts).join("\n"));
    }
}
