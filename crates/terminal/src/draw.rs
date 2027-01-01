//! Turns the state of a measurement into lines of text. Knows nothing about the terminal except its size.

use std::net::IpAddr;

use glowping_core::{Level, Mark, Row, Station, Texts};
use glowping_shared::measure::{Comparison, Update};

/// Wider than this, names and networks leave too little for the history.
const STATION: usize = 46;
const NETWORK: usize = 26;
const HISTORY: std::ops::RangeInclusive<usize> = 8..=60;
/// Free columns between two columns of the table.
const GAP: usize = 2;
/// Changes below this many milliseconds are nothing worth seeing.
const CALM: f32 = 10.0;

/// What the terminal can show.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub colors: bool,
    /// Only characters that even the text console of the kernel has.
    pub simple: bool,
}

pub struct Scene<'a> {
    pub host: &'a str,
    pub ip: IpAddr,
    pub seconds: u64,
    pub update: &'a Update,
    /// Addresses instead of names.
    pub numeric: bool,
    /// The IP version that could be measured as well.
    pub other: Option<u8>,
    /// Explain the keys. Makes no sense any more once the measurement is over.
    pub keys: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Plain,
    Strong,
    Faint,
    Good,
    Warn,
    Bad,
}

impl Tone {
    fn code(self) -> &'static str {
        match self {
            Self::Plain => "",
            Self::Strong => "\x1b[1m",
            Self::Faint => "\x1b[2m",
            Self::Good => "\x1b[32m",
            Self::Warn => "\x1b[33m",
            Self::Bad => "\x1b[31m",
        }
    }
}

/// A piece of a line, or a whole one.
#[derive(Clone, Debug, Default)]
struct Line(Vec<(String, Tone)>);

impl Line {
    fn of(text: impl Into<String>, tone: Tone) -> Self {
        Self::default().and(text, tone)
    }

    /// Names come from strangers: control characters in them could do all kinds of things to a terminal.
    fn and(mut self, text: impl Into<String>, tone: Tone) -> Self {
        let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
        let text: String = text.into();
        self.0.push((text.chars().filter(|&c| !hidden(c)).collect(), tone));
        self
    }

    fn width(&self) -> usize {
        self.0.iter().map(|(text, _)| text.chars().count()).sum()
    }

    fn cut(mut self, width: usize, look: Look) -> Self {
        if self.width() <= width {
            return self;
        }
        let mut left = width.saturating_sub(1);
        for (text, _) in &mut self.0 {
            let here = text.chars().count().min(left);
            *text = text.chars().take(here).collect();
            left -= here;
        }
        self.0.push(((if look.simple { "~" } else { "…" }).chars().take(width).collect(), Tone::Faint));
        self
    }

    /// Exactly as wide as asked for.
    fn fill(self, width: usize, right: bool, look: Look) -> Self {
        let mut line = self.cut(width, look);
        let space = (" ".repeat(width - line.width()), Tone::Plain);
        line.0.insert(if right { 0 } else { line.0.len() }, space);
        line
    }

    fn join(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    fn write(&self, look: Look) -> String {
        let mut out = String::new();
        for (text, tone) in self.0.iter().filter(|(text, _)| !text.is_empty()) {
            let text = if look.simple { text.replace(['–', '—'], "-") } else { text.clone() };
            if look.colors && *tone != Tone::Plain {
                out += tone.code();
                out += &text;
                out += "\x1b[0m";
            } else {
                out += &text;
            }
        }
        out.truncate(out.trim_end_matches(' ').len());
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Number,
    Station,
    Network,
    Loss,
    Sent,
    Best,
    Average,
    Worst,
    Last,
    Jitter,
}

struct Column {
    kind: Kind,
    title: String,
    cells: Vec<Line>,
    most: usize,
}

impl Column {
    fn width(&self) -> usize {
        let widest = self.cells.iter().map(Line::width).max().unwrap_or(0).max(self.title.chars().count());
        widest.min(self.most)
    }
}

fn clock(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// The response times of the latest rounds, one character each. Lost packets stand out if they matter.
fn history(row: &Row, station: &Station, width: usize, look: Look) -> Line {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    const SIMPLE: [char; 5] = ['_', '.', '-', '=', '#'];
    let bars: &[char] = if look.simple { &SIMPLE } else { &BARS };
    let samples = &row.samples[row.samples.len().saturating_sub(width)..];
    let mut times: Vec<f32> = samples.iter().flatten().copied().filter(|ms| *ms >= 0.0).collect();
    times.sort_by(f32::total_cmp);
    let low = times.first().copied().unwrap_or(0.0);
    // A single outlier must not flatten everything else.
    let high = times.get(times.len() * 95 / 100).copied().unwrap_or(0.0).max(low + CALM.max(low / 2.0));
    let (lost, tone) = match (station.mark, look.simple) {
        (Some(Mark::Hit), false) => ('×', Tone::Bad),
        (Some(Mark::Hit), true) => ('x', Tone::Bad),
        (_, false) => ('·', Tone::Faint),
        (_, true) => (' ', Tone::Faint),
    };
    let mut line = Line::default();
    for sample in samples {
        let (sign, tone) = match *sample {
            None => (' ', Tone::Plain),
            Some(ms) if ms < 0.0 => (lost, tone),
            Some(ms) => {
                let share = ((ms - low) / (high - low)).clamp(0.0, 1.0);
                (bars[(share * (bars.len() - 1) as f32).round() as usize], Tone::Plain)
            }
        };
        match line.0.last_mut() {
            Some((text, before)) if *before == tone => text.push(sign),
            _ => line.0.push((sign.into(), tone)),
        }
    }
    line
}

fn name_of(scene: &Scene, row: &Row, texts: &Texts) -> Line {
    let Some(ip) = row.ip else {
        return match row.target {
            true if scene.numeric => Line::of(scene.ip.to_string(), Tone::Strong),
            true => Line::of(scene.host, Tone::Strong),
            false => Line::of(texts.plain("ui.silent"), Tone::Faint),
        };
    };
    let name = if scene.numeric {
        ip.to_string()
    } else if row.target {
        scene.host.to_string()
    } else {
        scene.update.table.names.get(&ip).cloned().unwrap_or_else(|| ip.to_string())
    };
    let line = Line::of(name, if row.target { Tone::Strong } else { Tone::Plain });
    match row.others.len() {
        0 => line,
        more => line.and(format!(" +{more}"), Tone::Faint),
    }
}

fn columns(scene: &Scene, texts: &Texts) -> Vec<Column> {
    let titles = texts.list("ui.columns");
    let title = |n: usize| titles.get(n).cloned().unwrap_or_default();
    let table = &scene.update.table;
    let column = |kind: Kind, title: String, most: usize, cell: &dyn Fn(&Row, &Station) -> Line| Column {
        kind,
        title,
        most,
        cells: table.view.rows.iter().zip(&table.stations).map(|(row, station)| cell(row, station)).collect(),
    };
    let known = |row: &Row| row.received > 0 || row.target;
    let time = |value: fn(&Row) -> Option<f32>| {
        move |row: &Row, _: &Station| {
            let text = value(row).map_or_else(|| "–".into(), |ms| texts.decimal(ms));
            Line::of(text, if row.received > 0 { Tone::Plain } else { Tone::Faint })
        }
    };
    vec![
        column(Kind::Number, "#".into(), 3, &|row, _| {
            Line::of(row.nr.map(|nr| nr.to_string()).unwrap_or_default(), Tone::Faint)
        }),
        column(Kind::Station, title(1), STATION, &|row, _| name_of(scene, row, texts)),
        column(Kind::Network, texts.plain("ui.network"), NETWORK, &|_, station| {
            Line::of(station.network.clone().unwrap_or_default(), Tone::Faint)
        }),
        column(Kind::Loss, title(2), 9, &|row, station| {
            let tone = match station.mark {
                Some(Mark::Hit) => Tone::Bad,
                _ if row.loss > 0.0 || !known(row) => Tone::Faint,
                _ => Tone::Plain,
            };
            Line::of(if known(row) { texts.percent(row.loss) } else { "–".into() }, tone)
        }),
        column(Kind::Sent, title(3), 9, &|row, _| {
            Line::of(row.sent.to_string(), if known(row) { Tone::Plain } else { Tone::Faint })
        }),
        column(Kind::Best, title(5), 12, &time(|row| row.best)),
        column(Kind::Average, title(6), 12, &time(|row| row.average)),
        column(Kind::Worst, title(7), 12, &time(|row| row.worst)),
        column(Kind::Last, title(8), 12, &time(|row| row.last)),
        column(Kind::Jitter, title(9), 12, &time(|row| row.jitter)),
    ]
}

/// Narrows the table step by step until it fits: what matters least goes first.
fn fit(columns: &mut Vec<Column>, width: usize) {
    let steps: [(Kind, usize); 9] = [
        (Kind::Network, 16),
        (Kind::Station, 32),
        (Kind::Jitter, 0),
        (Kind::Network, 0),
        (Kind::Station, 24),
        (Kind::Worst, 0),
        (Kind::Best, 0),
        (Kind::Station, 14),
        (Kind::Sent, 0),
    ];
    for (kind, most) in steps {
        if total(columns) <= width {
            return;
        }
        if most == 0 {
            columns.retain(|column| column.kind != kind);
        } else if let Some(column) = columns.iter_mut().find(|column| column.kind == kind) {
            column.most = most;
        }
    }
}

fn total(columns: &[Column]) -> usize {
    columns.iter().map(Column::width).sum::<usize>() + GAP * columns.len().saturating_sub(1)
}

fn table(scene: &Scene, width: usize, look: Look, texts: &Texts) -> Vec<Line> {
    let mut columns = columns(scene, texts);
    fit(&mut columns, width);
    let room = (width.saturating_sub(total(&columns) + GAP)).min(*HISTORY.end());
    let room = if room >= *HISTORY.start() { room } else { 0 };
    let gap = || Line::of(" ".repeat(GAP), Tone::Plain);
    let left = |kind: Kind| matches!(kind, Kind::Station | Kind::Network);

    let mut lines = vec![Line::default(); scene.update.table.view.rows.len() + 1];
    for (i, column) in columns.iter().enumerate() {
        let size = column.width();
        let cells = [Line::of(column.title.clone(), Tone::Faint)].into_iter().chain(column.cells.iter().cloned());
        for (line, cell) in lines.iter_mut().zip(cells) {
            let before = if i > 0 { gap() } else { Line::default() };
            *line = std::mem::take(line).join(before).join(cell.fill(size, !left(column.kind), look));
        }
    }
    if room > 0 {
        let title = texts.list("ui.columns").get(10).cloned().unwrap_or_default();
        let charts = scene.update.table.view.rows.iter().zip(&scene.update.table.stations);
        let cells = [Line::of(title, Tone::Faint)]
            .into_iter()
            .chain(charts.map(|(row, station)| history(row, station, room, look)));
        for (line, cell) in lines.iter_mut().zip(cells) {
            *line = std::mem::take(line).join(gap()).join(cell.cut(room, look));
        }
    }
    lines
}

fn comparison(scene: &Scene, texts: &Texts) -> Option<Line> {
    let one = |side: &Comparison, name: String| {
        let result = side.average.map_or_else(|| texts.plain("ui.noAnswer"), |ms| format!("{} ms", texts.decimal(ms)));
        let line = Line::of(format!("  {name} "), Tone::Faint).and(result, Tone::Plain);
        if side.loss > 0.0 && side.average.is_some() {
            line.and(format!(", {}", texts.say("ui.loss", &[("percent", &texts.percent(side.loss))])), Tone::Warn)
        } else {
            line
        }
    };
    let reference = scene.update.reference.as_ref().map(|side| one(side, side.name.into()));
    let other = scene.update.other.as_ref().map(|side| one(side, if side.v6 { "IPv6" } else { "IPv4" }.into()));
    let all = [reference, other].into_iter().flatten().reduce(Line::join)?;
    Some(Line::of(texts.plain("ui.comparison"), Tone::Faint).join(all))
}

fn keys(scene: &Scene, texts: &Texts) -> Line {
    let key = |key: &str, text: String| Line::of(key, Tone::Strong).and(format!(" {text}   "), Tone::Faint);
    let names = if scene.numeric { "ui.hostName" } else { "ui.address" };
    let line = key("q", texts.plain("core.background.quit"))
        .join(key("n", texts.plain(names)))
        .join(key("r", texts.plain("ui.again")));
    match scene.other {
        Some(version) => line.join(key(&version.to_string(), texts.say("ui.switchTo", &[("v", &format!("IPv{version}"))]))),
        None => line,
    }
}

/// The whole picture, at most `height` lines.
pub fn draw(scene: &Scene, width: usize, height: usize, look: Look, texts: &Texts) -> Vec<String> {
    let statement = &scene.update.statement;
    let tone = match statement.level {
        Level::Good => Tone::Good,
        Level::Warn => Tone::Warn,
        Level::Bad => Tone::Bad,
        Level::Wait | Level::Note => Tone::Plain,
    };
    let mut head = Line::of("Glowping", Tone::Strong).and(format!("  {}", scene.host), Tone::Plain);
    if scene.ip.to_string() != scene.host {
        head = head.and(format!("  {}", scene.ip), Tone::Faint);
    }
    let time = clock(scene.seconds);
    let head = head.fill(width.saturating_sub(time.len() + 1), false, look).and(format!(" {time}"), Tone::Faint);

    let mark = if look.simple { "* " } else { "● " };
    let mut verdict = vec![Line::of(mark, tone).and(statement.title.clone(), Tone::Strong)];
    verdict.extend(
        wrap(&statement.text, width.saturating_sub(2))
            .into_iter()
            .map(|text| Line::of(format!("  {text}"), Tone::Plain)),
    );
    let mut table = table(scene, width, look, texts);
    let mut foot = comparison(scene, texts);
    let keys = scene.keys.then(|| keys(scene, texts));

    // In a low terminal first the air goes, then the comparison, then stations in the middle.
    let lines = |table: &[Line], foot: &Option<Line>| 1 + verdict.len() + table.len() + usize::from(foot.is_some()) + usize::from(keys.is_some());
    let airy = lines(&table, &foot) + 4 <= height;
    if lines(&table, &foot) > height {
        foot = None;
    }
    let over = lines(&table, &foot).saturating_sub(height);
    if over > 0 && table.len() > over + 3 {
        let end = table.len() - 1;
        table.splice(end - over - 1..end, [Line::of(if look.simple { "..." } else { "⋮" }, Tone::Faint)]);
    }
    let air = || airy.then(Line::default);
    let all = [head]
        .into_iter()
        .chain(air())
        .chain(verdict)
        .chain(air())
        .chain(table)
        .chain(air())
        .chain(foot)
        .chain(air())
        .chain(keys);
    all.take(height).map(|line| line.cut(width, look).write(look)).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use glowping_core::{RouteView, State, Statement, Verdict};
    use glowping_shared::measure::Table;

    use super::*;

    const PLAIN: Look = Look { colors: false, simple: false };

    fn update(stations: u8) -> Update {
        let row = |nr: u8| {
            let silent = nr == 2;
            let samples: Vec<Option<f32>> = (0..40)
                .map(|i| match (silent, i) {
                    (true, _) => Some(-1.0),
                    (_, 7) if nr == stations => Some(-1.0),
                    (_, 30) => Some(f32::from(nr) * 2.0 + 30.0),
                    (_, _) => Some(f32::from(nr) * 2.0),
                })
                .collect();
            Row {
                nr: Some(nr),
                target: nr == stations,
                ip: (!silent).then(|| IpAddr::from([203, 0, 113, nr])),
                others: vec![],
                sent: 40,
                received: if silent { 0 } else { 39 },
                loss: if silent { 100.0 } else { 2.5 },
                best: (!silent).then_some(2.0),
                average: (!silent).then_some(3.25),
                worst: (!silent).then_some(30.0),
                last: (!silent).then_some(2.0),
                jitter: (!silent).then_some(0.5),
                samples,
            }
        };
        let station = |nr: u8| Station {
            mark: (nr == stations).then_some(Mark::Hit),
            network: (nr > 2).then(|| "Example Networks Incorporated".into()),
            ..Station::default()
        };
        Update {
            table: Table {
                view: RouteView {
                    round: 40,
                    first: 1,
                    rows: (1..=stations).map(row).collect(),
                    trouble: None,
                },
                stations: (1..=stations).map(station).collect(),
                names: BTreeMap::from([(IpAddr::from([203, 0, 113, 1]), "router\x1b]0;gotcha\x07.example".into())]),
            },
            statement: Statement {
                level: Level::Good,
                title: "Everything is fine".into(),
                text: "No packet loss to example.com. This sentence goes on for a while so that it has to be wrapped somewhere.".into(),
            },
            other: Some(Comparison {
                name: "",
                v6: true,
                average: None,
                loss: 100.0,
            }),
            reference: Some(Comparison {
                name: "Cloudflare",
                v6: false,
                average: Some(11.24),
                loss: 1.0,
            }),
            next: None,
            state: State::Verdict(Verdict::Silent { until: None }),
        }
    }

    fn picture(update: &Update, width: usize, height: usize, look: Look) -> Vec<String> {
        let scene = Scene {
            host: "example.com",
            ip: "203.0.113.9".parse().unwrap(),
            seconds: 65,
            update,
            numeric: false,
            other: Some(6),
            keys: true,
        };
        draw(&scene, width, height, look, &Texts::included("en").unwrap())
    }

    #[test]
    fn fits_into_every_terminal() {
        for stations in [1, 5, 30] {
            let update = update(stations);
            for width in 1..180 {
                for height in [1, 5, 12, 24, 60] {
                    let lines = picture(&update, width, height, PLAIN);
                    assert!(lines.len() <= height);
                    assert!(lines.iter().all(|line| line.chars().count() <= width), "{width}x{height}: {lines:#?}");
                }
            }
        }
    }

    #[test]
    fn shows_what_matters() {
        let wide = picture(&update(5), 150, 30, PLAIN);
        let text = wide.join("\n");
        for wanted in [
            "example.com  203.0.113.9",
            "1:05",
            "● Everything is fine",
            "Example Networks",
            "Does not answer",
            "2.5%",
            "×",
            "Cloudflare 11.2 ms, 1.0% loss",
            "IPv6 No answer",
            "q Quit",
            "6 Measure over IPv6",
        ] {
            assert!(text.contains(wanted), "{wanted} is missing in\n{text}");
        }
        // 80 columns are the smallest usual size: the numbers stay, the network goes.
        let narrow = picture(&update(5), 80, 24, PLAIN).join("\n");
        assert!(narrow.contains("Average") && narrow.contains("Loss") && narrow.contains("router"), "{narrow}");
        // The target is always there, even if not all stations fit.
        let low = picture(&update(30), 100, 14, PLAIN);
        assert!(
            low.iter().any(|line| line.contains('⋮')) && low.iter().any(|line| line.trim_start().starts_with("30 ")),
            "{low:#?}"
        );
    }

    #[test]
    fn strangers_cannot_control_the_terminal() {
        let text = picture(&update(5), 120, 30, PLAIN).join("\n");
        assert!(!text.contains(['\x1b', '\x07']) && text.contains("router]0;gotcha.example"), "{text}");
        let simple = Look { colors: true, simple: true };
        let text = picture(&update(5), 120, 30, simple).join("\n");
        assert!(text.contains("\x1b[31m") && !text.contains(['●', '×', '▁', '…', '·', '–']), "{text}");
    }
}
