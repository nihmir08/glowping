//! The command line: with a target the window opens and measures it, with `--report` a table is printed instead.

use std::{io::Write, path::PathBuf, sync::Arc, thread, time::Duration};

use glowping_core::{clean_target, Format};
use serde::Serialize;

use crate::{
    measure::{Measure, INTERVAL},
    settings::Settings,
    system::console,
};

const FORBIDDEN: &str = "\
This system does not allow normal users to ping. To allow it, once and for all:

  echo 'net.ipv4.ping_group_range = 0 2147483647' | sudo tee /etc/sysctl.d/60-ping.conf
  sudo sysctl -p /etc/sysctl.d/60-ping.conf

Or start glowping as root.";

/// Rounds for a report if nothing else is said.
const CYCLES: u32 = 20;

const HELP: &str = "\
Shows where a connection loses packets.

Usage: glowping [target] [options]

  glowping github.com                 opens the window and starts measuring
  glowping github.com --report        measures in the console and prints a table

Options:
  -4, -6                 use IPv4 or IPv6
  -r, --report           print a table instead of opening the window
  -c, --cycles <number>  rounds for --report (default: 20)
  -i, --interval <sec>   seconds between two rounds for --report (default: 1)
  -n, --numeric          addresses instead of names in the table
  -f, --format <format>  text, csv, json or html
  -o, --output <file>    write to a file; its extension also decides the format
      --no-theme         open the window with the look of Windows
  -h, --help             this text
  -V, --version          version

The options of WinMTR (--size, --maxLRU) are accepted and ignored.
Exit code of --report: 0 target answers, 1 it does not or was not found, 2 wrong usage.
";

/// Under Linux the program with a window can do without one as well.
pub fn help() -> String {
    if cfg!(windows) {
        return HELP.into();
    }
    HELP.replace(
        "  glowping github.com --report ",
        "  glowping github.com -t              measures and shows the table live in the terminal\n  glowping github.com --report ",
    )
    .replace(
        "  -4, -6  ",
        "  -t, --terminal         show the table live in the terminal, as happens without a desktop\n  -4, -6  ",
    )
    .replace("the look of Windows", "the usual look")
}

const TERMINAL_HELP: &str = "\
Shows where a connection loses packets.

Usage: glowping <target> [options]

  glowping github.com                 measures and shows the table live
  glowping github.com --report        measures 20 rounds and prints a table

Options:
  -4, -6                 use IPv4 or IPv6
  -r, --report           print a table at the end instead of showing it live
  -c, --cycles <number>  rounds for --report (default: 20)
  -i, --interval <sec>   seconds between two rounds (default: 1)
  -n, --numeric          addresses instead of names in the table
  -f, --format <format>  text, csv, json or html, for --report
  -o, --output <file>    write to a file; its extension also decides the format
      --update           get the newest version of Glowping
  -h, --help             this text
  -V, --version          version

Keys: q quit, n names or addresses, r start again, 4 and 6 change the IP version.
Exit code: 0 target answers, 1 it does not or was not found, 2 wrong usage.
";

/// A target from the command line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Open {
    pub host: String,
    pub v6: bool,
}

#[derive(Debug, PartialEq)]
pub enum Wish {
    Window(Option<Open>),
    /// Show the table in the terminal as it develops.
    Live(Live),
    Report(Order),
    Print(String),
    Wrong(String),
    /// Get the newest version. Only the program for terminals does that here, the other one has a button for it.
    Update,
    /// Glowping is about to be removed from this computer.
    Uninstall,
}

#[derive(Debug, PartialEq)]
pub struct Live {
    pub open: Open,
    pub interval: Duration,
    /// Addresses instead of names.
    pub numeric: bool,
}

impl From<&Live> for Order {
    fn from(live: &Live) -> Self {
        Self {
            open: live.open.clone(),
            cycles: CYCLES,
            interval: live.interval,
            numeric: live.numeric,
            format: Format::Text,
            output: None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Order {
    open: Open,
    cycles: u32,
    interval: Duration,
    numeric: bool,
    format: Format,
    output: Option<PathBuf>,
}

/// What the program with a window should do. `args` without the name of the program.
pub fn understand(args: impl Iterator<Item = String>) -> Wish {
    parse(args, true)
}

/// What the program without a window should do.
pub fn understand_terminal(args: impl Iterator<Item = String>) -> Wish {
    parse(args, false)
}

fn parse(args: impl Iterator<Item = String>, window: bool) -> Wish {
    let explanation = || if window { help() } else { TERMINAL_HELP.into() };
    // `--cycles=5` is the same as `--cycles 5`.
    let split = |arg: String| match arg.split_once('=') {
        Some((name, value)) if name.starts_with("--") => vec![name.to_string(), value.to_string()],
        _ => vec![arg],
    };
    let mut args = args.flat_map(split).collect::<Vec<_>>().into_iter();
    let mut live = false;
    let (mut host, mut v6, mut report, mut cycles, mut interval, mut numeric, mut format, mut output) = (None, false, false, CYCLES, INTERVAL, false, None, None);
    while let Some(arg) = args.next() {
        let mut number = |least: f64, most: f64| {
            let value = args
                .next()
                .and_then(|value| value.replace(',', ".").parse::<f64>().ok())
                .filter(|value| (least..=most).contains(value));
            value.ok_or_else(|| Wish::Wrong(format!("{arg} needs a number from {least} to {most}.")))
        };
        match arg.as_str() {
            // Read by `main` itself.
            "--no-theme" if window => {}
            "-t" | "--terminal" if window && cfg!(target_os = "linux") => live = true,
            "--update" if !window => return Wish::Update,
            "--uninstall" if window => return Wish::Uninstall,
            "-h" | "--help" | "/?" => return Wish::Print(explanation()),
            "-V" | "--version" => return Wish::Print(format!("Glowping {}\n", env!("CARGO_PKG_VERSION"))),
            "-4" => v6 = false,
            "-6" => v6 = true,
            "-r" | "--report" => report = true,
            "-n" | "--numeric" => numeric = true,
            "-c" | "--cycles" => match number(1.0, 100_000.0) {
                Ok(value) => cycles = value as u32,
                Err(wrong) => return wrong,
            },
            "-i" | "--interval" => match number(0.2, 3600.0) {
                Ok(value) => interval = Duration::from_secs_f64(value),
                Err(wrong) => return wrong,
            },
            "-s" | "--size" | "-m" | "--maxLRU" => drop(args.next()),
            "-f" | "--format" => match args.next().as_deref().and_then(Format::from_extension) {
                Some(value) => format = Some(value),
                None => return Wish::Wrong(format!("{arg} needs one of: text, csv, json, html.")),
            },
            "-o" | "--output" => match args.next() {
                Some(value) => output = Some(PathBuf::from(value)),
                None => return Wish::Wrong(format!("{arg} needs a file.")),
            },
            _ if arg.starts_with('-') => return Wish::Wrong(format!("Unknown option {arg}. Help: glowping --help")),
            _ if host.is_some() => return Wish::Wrong("Only one target at a time.".into()),
            _ => match clean_target(&arg) {
                Some(value) => host = Some(value),
                None => return Wish::Wrong(format!("{arg} is not a target.")),
            },
        }
    }
    let open = host.map(|host| Open { host, v6 });
    if !report && !live && window {
        return Wish::Window(open);
    }
    let open = match open {
        Some(open) => open,
        None if report => return Wish::Wrong("--report needs a target.".into()),
        // Started without anything: how does this work?
        None => return Wish::Print(explanation()),
    };
    if !report && output.is_none() && format.is_none() {
        return Wish::Live(Live { open, interval, numeric });
    }
    let by_file = output.as_ref().and_then(|file| Format::from_extension(file.extension()?.to_str()?));
    Wish::Report(Order {
        open,
        cycles,
        interval,
        numeric,
        format: format.or(by_file).unwrap_or(Format::Text),
        output,
    })
}

pub fn print(text: &str, error: bool) {
    console();
    // Nobody listening is no reason to fail.
    let _ = if error {
        writeln!(std::io::stderr(), "{text}")
    } else {
        write!(std::io::stdout(), "{text}")
    };
}

/// Explains why nothing can be measured. Returns the exit code.
pub fn failed(error: &std::io::Error) -> i32 {
    if cfg!(target_os = "linux") && error.kind() == std::io::ErrorKind::PermissionDenied {
        eprintln!("{FORBIDDEN}");
    } else {
        eprintln!("{error}");
    }
    1
}

pub fn report(order: &Order) -> i32 {
    console();
    let settings = Arc::new(Settings::load(None));
    let texts = settings.texts();
    let measure = match Measure::new(settings, None) {
        Ok(measure) => measure,
        Err(error) => return failed(&error),
    };
    let started = match measure.start(&order.open.host, order.open.v6, order.interval, None) {
        Ok(started) => started,
        Err(_) => {
            eprintln!("{} was not found.", order.open.host);
            return 1;
        }
    };
    // The names are looked up on the side while measuring; the first look starts that.
    let rounds = || measure.look(started.id).map_or(0, |update| update.table.view.round);
    while rounds() < order.cycles {
        thread::sleep(order.interval.min(Duration::from_millis(200)));
    }
    // The last round needs a moment to come back; packets still missing then were lost.
    thread::sleep(Duration::from_millis(if order.interval < Duration::from_secs(1) { 800 } else { 1000 }).min(order.interval * 3 / 4 + Duration::from_millis(200)));
    measure.stop(started.id);
    let Some(mut report) = measure.report(started.id) else { return 1 };
    if order.numeric {
        report.names.clear();
    }
    let answers = report.rows.last().is_some_and(|row| row.received > 0);
    let mut text = report.write(order.format, &texts);
    if order.format == Format::Text {
        text += &format!("   {} {}\r\n", report.statement.title, report.statement.text);
    }
    if cfg!(not(windows)) && order.format == Format::Text {
        text = text.replace("\r\n", "\n");
    }
    let written = match &order.output {
        Some(file) => std::fs::write(file, text),
        // Only files need the mark that makes Excel recognize UTF-8.
        None => std::io::stdout().write_all(text.trim_start_matches('\u{feff}').as_bytes()),
    };
    if let Err(error) = written {
        eprintln!("{error}");
        return 1;
    }
    i32::from(!answers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Wish {
        understand(line.split_whitespace().map(String::from))
    }

    fn open(host: &str, v6: bool) -> Open {
        Open { host: host.into(), v6 }
    }

    #[test]
    fn understands_what_is_wanted() {
        assert_eq!(parse(""), Wish::Window(None));
        assert_eq!(parse("https://github.com/x -6"), Wish::Window(Some(open("github.com", true))));
        assert_eq!(
            parse("--interval 1 --size 64 -m 128 github.com"),
            Wish::Window(Some(open("github.com", false))),
            "the options of WinMTR"
        );
        let order = Order {
            open: open("1.1.1.1", false),
            cycles: 5,
            interval: Duration::from_millis(500),
            numeric: true,
            format: Format::Csv,
            output: Some("a.csv".into()),
        };
        assert_eq!(parse("-r 1.1.1.1 --cycles=5 -i 0,5 -n -o a.csv"), Wish::Report(order));
        assert!(matches!(
            parse("-r host -f html"),
            Wish::Report(Order {
                format: Format::Html,
                cycles: 20,
                ..
            })
        ));
        assert!(matches!(parse("--help"), Wish::Print(_)));
    }

    #[test]
    fn without_a_window_the_table_is_live() {
        let parse = |line: &str| understand_terminal(line.split_whitespace().map(String::from));
        let live = Live {
            open: open("github.com", true),
            interval: Duration::from_millis(500),
            numeric: true,
        };
        assert_eq!(parse("github.com -6 -i 0.5 -n"), Wish::Live(live));
        assert!(matches!(parse("github.com -r"), Wish::Report(Order { cycles: 20, .. })));
        assert!(
            matches!(parse("github.com -o a.json"), Wish::Report(Order { format: Format::Json, .. })),
            "a file means a report"
        );
        assert!(matches!((parse(""), parse("--help")), (Wish::Print(a), Wish::Print(b)) if a == b && a.contains("Keys:")));
        assert!(matches!((parse("-r"), parse("--no-theme x")), (Wish::Wrong(_), Wish::Wrong(_))));
    }

    #[test]
    fn says_what_is_wrong() {
        for line in ["-r", "a b", "--nonsense", "-c", "-c 0 host", "-c many host", "-f doc host", "-r host -o"] {
            assert!(matches!(parse(line), Wish::Wrong(_)), "{line}");
        }
    }
}
