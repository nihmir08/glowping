//! A measurement as text, table or web page, to pass on.

use std::{collections::BTreeMap, fmt::Write, net::IpAddr};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    route::Row,
    texts::Texts,
    verdict::{Mark, Part},
    wording::{Level, Statement},
};

/// What is known about the station in a row besides its numbers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Station {
    pub part: Option<Part>,
    pub mark: Option<Mark>,
    pub network: Option<String>,
    pub asn: Option<u32>,
    pub country: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// The table WinMTR copies to the clipboard. Support staff all over the world know it.
    Text,
    Csv,
    Json,
    Html,
}

impl Format {
    pub fn from_extension(extension: &str) -> Option<Self> {
        Some(match extension.to_ascii_lowercase().as_str() {
            "txt" | "text" => Self::Text,
            "csv" => Self::Csv,
            "json" => Self::Json,
            "html" | "htm" => Self::Html,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Report {
    pub host: String,
    pub ip: IpAddr,
    /// Beginning as people read it, in local time.
    pub began: String,
    /// The same for programs, as in RFC 3339.
    pub began_utc: String,
    pub seconds: u64,
    /// One entry per row each.
    pub rows: Vec<Row>,
    pub stations: Vec<Station>,
    pub names: BTreeMap<IpAddr, String>,
    pub statement: Statement,
}

impl Report {
    pub fn write(&self, format: Format, texts: &Texts) -> String {
        match format {
            Format::Text => self.text(),
            Format::Csv => self.csv(texts),
            Format::Json => serde_json::to_string_pretty(&self.json()).unwrap_or_default(),
            Format::Html => self.html(texts),
        }
    }

    /// The registered name of a station, otherwise its address.
    fn technical_name(&self, row: &Row) -> String {
        match row.ip {
            _ if row.target => self.host.clone(),
            Some(ip) => self.names.get(&ip).cloned().unwrap_or_else(|| ip.to_string()),
            None => String::new(),
        }
    }

    /// What the table in the window shows: at home the device, elsewhere the network.
    fn friendly_name(&self, row: &Row, station: &Station, texts: &Texts) -> String {
        let own = row.ip.and_then(|ip| self.names.get(&ip));
        match row.ip {
            _ if row.target => self.host.clone(),
            None => texts.plain("ui.silent"),
            Some(ip) if station.part == Some(Part::Home) => own.cloned().unwrap_or_else(|| ip.to_string()),
            Some(ip) => station.network.as_ref().or(own).cloned().unwrap_or_else(|| ip.to_string()),
        }
    }

    fn text(&self) -> String {
        let names: Vec<String> = self.rows.iter().map(|row| self.technical_name(row)).collect();
        // As wide as in WinMTR, wider only if a name needs it.
        let width = names.iter().map(|name| name.chars().count()).max().unwrap_or(0).max(40);
        let line = "-".repeat(width + 50);
        let columns = ["%", "Sent", "Recv", "Best", "Avrg", "Wrst", "Last"];
        let mut out = format!("|{line}|\r\n|{:^1$}|\r\n", "WinMTR statistics", width + 50);
        let _ = write!(out, "|{:>width$} - {:>4} |", "Host", columns[0]);
        columns[1..].iter().for_each(|name| {
            let _ = write!(out, " {name:>4} |");
        });
        let _ = write!(out, "\r\n|{}|{}\r\n", "-".repeat(width + 8), "------|".repeat(6));
        for (row, name) in self.rows.iter().zip(&names) {
            // Like WinMTR: silent stations stay in the table, whole milliseconds, zero without an answer.
            let name = if name.is_empty() { "No response from host" } else { name };
            let whole = |value: Option<f32>| value.unwrap_or(0.0).round() as u32;
            let _ = write!(out, "|{name:>width$} - {:>4} |", row.loss.round() as u32);
            for value in [row.sent, row.received, whole(row.best), whole(row.average), whole(row.worst), whole(row.last)] {
                let _ = write!(out, " {value:>4} |");
            }
            out.push_str("\r\n");
        }
        let _ = write!(out, "|{}|{}\r\n", "_".repeat(width + 8), "______|".repeat(6));
        let _ = write!(out, "   Glowping {}, {}\r\n", env!("CARGO_PKG_VERSION"), self.began);
        out
    }

    /// Opens correctly in Excel with a double click: German versions expect semicolons and decimal commas.
    fn csv(&self, texts: &Texts) -> String {
        let (separator, titles) = (texts.separator(), texts.list("core.file.columns"));
        let field = |text: &str| {
            let text = text.trim_start_matches(['=', '+', '-', '@']);
            if text.contains([separator, '"', '\n']) {
                format!("\"{}\"", text.replace('"', "\"\""))
            } else {
                text.to_string()
            }
        };
        let number = |value: Option<f32>| value.map(|value| texts.decimal(value)).unwrap_or_default();
        let mut out = String::from("\u{feff}");
        let mut line = |fields: Vec<String>| {
            for (i, field) in fields.iter().enumerate() {
                if i > 0 {
                    out.push(separator);
                }
                out.push_str(field);
            }
            out.push_str("\r\n");
        };
        line(titles);
        for (row, station) in self.rows.iter().zip(&self.stations) {
            let mut fields = vec![
                row.nr.map(|nr| nr.to_string()).unwrap_or_default(),
                field(&self.technical_name(row)),
                row.ip.map(|ip| ip.to_string()).unwrap_or_default(),
            ];
            fields.push(field(station.network.as_deref().unwrap_or_default()));
            fields.extend([texts.decimal(row.loss), row.sent.to_string(), row.received.to_string()]);
            fields.extend([row.best, row.average, row.worst, row.last, row.jitter].map(number));
            line(fields);
        }
        out
    }

    fn json(&self) -> Value {
        let round = |value: Option<f32>| value.map(|value| (f64::from(value) * 100.0).round() / 100.0);
        let stations: Vec<Value> = (self.rows.iter().zip(&self.stations))
            .map(|(row, station)| {
                json!({
                    "nr": row.nr, "target": row.target, "address": row.ip, "otherAddresses": row.others, "name": row.ip.and_then(|ip| self.names.get(&ip)),
                    "network": station.network, "asn": station.asn, "country": station.country,
                    "sent": row.sent, "received": row.received, "lossPercent": round(Some(row.loss)),
                    "best": round(row.best), "average": round(row.average), "worst": round(row.worst), "last": round(row.last), "jitter": round(row.jitter),
                    "samples": row.samples.iter().map(|&ms| round(ms)).collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({
            "program": "Glowping", "version": env!("CARGO_PKG_VERSION"), "target": self.host, "address": self.ip, "began": self.began_utc, "seconds": self.seconds,
            "verdict": { "level": self.statement.level, "title": self.statement.title, "text": self.statement.text },
            "stations": stations,
        })
    }

    fn html(&self, texts: &Texts) -> String {
        let titles = texts.list("ui.columns");
        let host = escape(&self.host);
        let state = match self.statement.level {
            Level::Good => "good",
            Level::Warn => "warn",
            Level::Bad => "bad",
            Level::Wait | Level::Note => "note",
        };
        let time = format!("{}:{:02}", self.seconds / 60, self.seconds % 60);
        let time = texts.say("ui.minutes", &[("time", &time)]);
        let mut out = format!(
            "<!doctype html>\n<html lang=\"{}\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{host} – Glowping</title>\n<style>{STYLE}</style></head>\n<body><h1>{host}</h1>\n<p class=\"sub\">{}, {}, {time}</p>\n<p class=\"info {state}\"><b>{}</b> {}</p>\n<div class=\"card\"><table><thead><tr>",
            texts.code(),
            self.ip,
            escape(&self.began),
            escape(&self.statement.title),
            escape(&self.statement.text),
        );
        titles.iter().for_each(|title| {
            let _ = write!(out, "<th>{title}</th>");
        });
        out.push_str("</tr></thead>\n<tbody>\n");
        for (row, station) in self.rows.iter().zip(&self.stations) {
            let known = row.received > 0 || row.target;
            let name = self.friendly_name(row, station, texts);
            let address = row.ip.map(|ip| ip.to_string()).filter(|ip| *ip != name).unwrap_or_default();
            let hint = row
                .ip
                .and_then(|ip| self.names.get(&ip))
                .map(|name| format!(" title=\"{}\"", escape(name)))
                .unwrap_or_default();
            let class = if !known {
                " class=\"silent\""
            } else if row.target {
                " class=\"target\""
            } else {
                ""
            };
            let loss = if station.mark == Some(Mark::Hit) { " class=\"hit\"" } else { "" };
            let _ = write!(
                out,
                "<tr{class}><td>{}</td><td{hint}>{} <small>{address}</small></td>",
                row.nr.map(|nr| nr.to_string()).unwrap_or_default(),
                escape(&name)
            );
            if known {
                let _ = write!(out, "<td{loss}>{}</td><td>{}</td><td>{}</td>", texts.percent(row.loss), row.sent, row.received);
                for value in [row.best, row.average, row.worst, row.last, row.jitter] {
                    let _ = write!(out, "<td>{}</td>", value.map_or("–".into(), |value| texts.decimal(value)));
                }
                let _ = writeln!(out, "<td>{}</td></tr>", chart(&row.samples));
            } else {
                let _ = writeln!(out, "{}<td></td></tr>", "<td>–</td>".repeat(8));
            }
        }
        let _ = write!(out, "</tbody></table></div>\n<p class=\"sub\">Glowping {}</p></body></html>\n", env!("CARGO_PKG_VERSION"));
        out
    }
}

const STYLE: &str = "\
:root{color-scheme:light dark;--back:#f3f3f3;--card:#fff;--line:#0001;--text:#1b1b1b;--soft:#5f5f5f;--good:#0f7b0f;--warn:#9d5d00;--bad:#c42b1c;--chart:#0067c0}\
@media(prefers-color-scheme:dark){:root{--back:#202020;--card:#2b2b2b;--line:#fff2;--text:#fff;--soft:#c5c5c5;--good:#6ccb5f;--warn:#fce100;--bad:#ff99a4;--chart:#4cc2ff}}\
body{max-width:1120px;margin:32px auto;padding:0 20px;background:var(--back);color:var(--text);font:14px/20px 'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif}\
h1{margin:0;font-size:28px;line-height:36px;font-weight:600}.sub{color:var(--soft)}\
.info{padding:13px 16px;border-radius:4px;background:var(--card);border-left:3px solid var(--state,var(--soft))}.info b{margin-right:8px;font-weight:600}.good{--state:var(--good)}.warn{--state:var(--warn)}.bad{--state:var(--bad)}\
.card{overflow-x:auto;border-radius:4px;background:var(--card)}table{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}\
th,td{height:40px;padding:0 10px;text-align:right;white-space:nowrap}th{height:36px;border-bottom:1px solid var(--line);color:var(--soft);font-size:12px;font-weight:400}\
th:nth-child(-n+2),td:nth-child(-n+2){text-align:left}small{margin-left:6px;color:var(--soft)}.silent{color:var(--soft)}.target td:nth-child(2){font-weight:600}.hit{color:var(--bad);font-weight:600}svg{display:block;margin-left:auto}";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The last 150 rounds as in the window: response times as a line, lost packets as bars.
fn chart(samples: &[Option<f32>]) -> String {
    let shown = &samples[samples.len().saturating_sub(150)..];
    let highest = shown.iter().flatten().fold(10.0_f32, |highest, &ms| highest.max(ms));
    let first = 150 - shown.len();
    let (mut line, mut lost) = (String::new(), String::new());
    for (i, ms) in shown.iter().enumerate() {
        let x = first + i;
        match ms {
            Some(ms) if *ms < 0.0 => {
                let _ = write!(lost, "M{x} 2v20");
            }
            Some(ms) => {
                let step = if line.is_empty() { 'M' } else { 'L' };
                let _ = write!(line, "{step}{x} {:.1}", 22.0 - ms / highest * 19.0);
            }
            None => {}
        }
    }
    format!("<svg width=\"150\" height=\"24\"><path d=\"{lost}\" stroke=\"var(--bad)\" stroke-width=\"1.5\"/><path d=\"{line}\" fill=\"none\" stroke=\"var(--chart)\" stroke-width=\"1.5\" stroke-linejoin=\"round\"/></svg>")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texts::tests::{english, german};

    fn report() -> Report {
        let ip = |n: u8| IpAddr::from([203, 0, 113, n]);
        let row = |nr: u8, ip: Option<IpAddr>, received: u32| Row {
            nr: Some(nr),
            target: nr == 3,
            ip,
            others: Vec::new(),
            sent: 40,
            received,
            loss: (40 - received) as f32 * 2.5,
            best: ip.map(|_| 9.4),
            average: ip.map(|_| 12.56),
            worst: ip.map(|_| 148.2),
            last: ip.map(|_| 11.0),
            jitter: ip.map(|_| 2.04),
            samples: vec![Some(12.0), Some(-1.0), None, Some(14.0)],
        };
        let station = |part, network: Option<&str>, mark| Station {
            part,
            mark,
            network: network.map(Into::into),
            asn: network.map(|_| 64500),
            country: network.map(|_| "DE".into()),
        };
        Report {
            host: "example.org".into(),
            ip: ip(3),
            began: "31.12.2026, 17:05".into(),
            began_utc: "2026-12-31T16:05:00Z".into(),
            seconds: 95,
            rows: vec![row(1, Some(ip(1)), 40), row(2, None, 0), row(3, Some(ip(3)), 37)],
            stations: vec![
                station(Some(Part::Provider), Some("Müller; \"Netz\" <AG>"), None),
                Station::default(),
                station(Some(Part::Target), Some("Example"), Some(Mark::Hit)),
            ],
            names: [(ip(1), "gw.example".to_string())].into(),
            statement: Statement {
                level: Level::Bad,
                title: "Beim Ziel gehen Pakete verloren".into(),
                text: "7,5 %".into(),
            },
        }
    }

    #[test]
    fn text_has_the_columns_of_winmtr() {
        let text = report().text();
        let lines: Vec<&str> = text.split("\r\n").collect();
        assert_eq!(lines[2], "|                                    Host -    % | Sent | Recv | Best | Avrg | Wrst | Last |");
        assert_eq!(lines[4], "|                              gw.example -    0 |   40 |   40 |    9 |   13 |  148 |   11 |");
        assert_eq!(lines[5], "|                   No response from host -  100 |   40 |    0 |    0 |    0 |    0 |    0 |");
        assert_eq!(lines[6], "|                             example.org -    8 |   40 |   37 |    9 |   13 |  148 |   11 |");
        assert!(lines[..8].iter().all(|line| line.chars().count() == 92 && line.ends_with('|')), "{text}");

        let mut long = report();
        long.host = "a-really-long-name.pools.some-provider.example".into();
        let text = long.text();
        let lines: Vec<usize> = text.split("\r\n").take(8).map(|line| line.chars().count()).collect();
        assert!(lines.iter().all(|&width| width == 98), "{lines:?}\n{text}");
    }

    #[test]
    fn csv_fits_the_language() {
        let text = report().csv(&german());
        let lines: Vec<&str> = text.trim_start_matches('\u{feff}').split("\r\n").collect();
        assert_eq!(lines[1], "1;gw.example;203.0.113.1;\"Müller; \"\"Netz\"\" <AG>\";0,0;40;40;9,4;12,6;148,2;11,0;2,0");
        assert_eq!(lines[2], "2;;;;100,0;40;0;;;;;");
        assert!(report().csv(&english()).contains("3,example.org,203.0.113.3,Example,7.5,40,37,9.4,12.6,148.2,11.0,2.0"));
    }

    #[test]
    fn json_keeps_everything() {
        let json: Value = serde_json::from_str(&report().write(Format::Json, &german())).unwrap();
        assert_eq!(
            (&json["target"], &json["seconds"], &json["began"]),
            (&"example.org".into(), &95.into(), &"2026-12-31T16:05:00Z".into())
        );
        assert_eq!(
            (&json["stations"][0]["average"], &json["stations"][0]["samples"][1], &json["stations"][1]["address"]),
            (&12.56.into(), &(-1.0).into(), &Value::Null)
        );
    }

    #[test]
    fn html_is_safe_and_complete() {
        let html = report().html(&german());
        assert!(html.contains("Müller; &quot;Netz&quot; &lt;AG&gt;") && !html.contains("<AG>"));
        assert!(html.contains("<td class=\"hit\">7,5 %</td>") && html.contains("Antwortet nicht") && html.contains("1:35 Minuten"));
        assert_eq!(html.matches("<tr").count(), 4);
        assert_eq!(html.matches("<svg").count(), 2);
    }
}
