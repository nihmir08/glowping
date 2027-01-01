use std::{
    io::Write,
    sync::Arc,
    time::{Duration, Instant},
};

use glowping_shared::{
    cli::{self, Live, Order},
    measure::{Measure, Started},
    settings::Settings,
};

use crate::{
    draw::{draw, Look, Scene},
    screen::{Key, Screen},
};

/// Pause between two pictures, at first and later.
const PACE: (Duration, Duration) = (Duration::from_millis(50), Duration::from_millis(200));
/// Width of the result that stays behind, if the terminal does not tell its own.
const WIDTH: usize = 100;

fn look() -> Look {
    let set = |name: &str| std::env::var(name).unwrap_or_default();
    let terminal = set("TERM");
    Look {
        // See no-color.org.
        colors: set("NO_COLOR").is_empty() && terminal != "dumb",
        simple: matches!(terminal.as_str(), "linux" | "dumb" | "vt100" | "vt220"),
    }
}

/// Shows a measurement until the user has seen enough. Returns the exit code: 0 if the target answers.
pub fn run(live: &Live) -> i32 {
    // Without a terminal on both sides there is nobody to watch: in a script or behind a pipe a table is more useful.
    if !Screen::possible() {
        return cli::report(&Order::from(live));
    }
    let settings = Arc::new(Settings::load(None));
    let texts = settings.texts();
    let measure = match Measure::new(settings, None) {
        Ok(measure) => measure,
        Err(error) => return cli::failed(&error),
    };
    let begin = |v6: bool| {
        let started = measure.start(&live.open.host, v6, live.interval, None);
        started.map(|started| (started, Instant::now())).map_err(|key| {
            eprintln!("{}: {}", live.open.host, texts.list(&format!("ui.troubles.{key}")).join(". "));
            1
        })
    };
    let (mut started, mut since) = match begin(live.open.v6) {
        Ok(begun) => begun,
        Err(code) => return code,
    };
    let (mut numeric, look) = (live.numeric, look());
    let picture = |started: &Started, since: Instant, numeric: bool, keys: bool, size: (usize, usize)| {
        let update = measure.look(started.id)?;
        let scene = Scene {
            host: &started.host,
            ip: started.ip,
            seconds: since.elapsed().as_secs(),
            update: &update,
            numeric,
            other: started.both.then_some(if started.v6 { 4 } else { 6 }),
            keys,
        };
        // The last column stays empty: clearing the rest of a full line would take its last character away.
        Some((draw(&scene, size.0.saturating_sub(1).max(1), size.1, look, &texts), update.table.view.round))
    };

    let mut screen = match Screen::open() {
        Ok(screen) => screen,
        Err(error) => return cli::failed(&error),
    };
    loop {
        let size = screen.size().unwrap_or((WIDTH, 30));
        let Some((lines, round)) = picture(&started, since, numeric, true, size) else { break };
        screen.show(lines);
        let pace = if round <= 2 { PACE.0 } else { PACE.1 };
        match screen.key(pace) {
            Some(Key::Quit) => break,
            Some(Key::Letter('n')) => numeric = !numeric,
            Some(Key::Letter(letter @ ('r' | '4' | '6'))) => {
                let v6 = match letter {
                    '4' => false,
                    '6' => true,
                    _ => started.v6,
                };
                if letter != 'r' && (v6 == started.v6 || !started.both) {
                    continue;
                }
                // The name may not be found any more; then the old measurement simply goes on.
                if let Ok(fresh) = measure.start(&live.open.host, v6, live.interval, None) {
                    measure.close(started.id);
                    (started, since) = (fresh, Instant::now());
                }
            }
            _ => {}
        }
    }
    let size = (screen.size().map_or(WIDTH, |size| size.0), usize::MAX);
    drop(screen);

    // What was found out stays visible in the terminal.
    measure.stop(started.id);
    if let Some((lines, _)) = picture(&started, since, numeric, false, size) {
        let _ = writeln!(std::io::stdout(), "{}", lines.join("\n"));
    }
    let answers = measure
        .look(started.id)
        .is_some_and(|update| update.table.view.rows.last().is_some_and(|row| row.received > 0));
    i32::from(!answers)
}
