//! Past measurements in a small database.
//!
//! Every measurement has one entry with its final table and one line per minute for the target. What the lines mean
//! (`state`) and what the table contains (`table`) is JSON written by the program; the database does not look inside.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

use rusqlite::{params, Connection, OptionalExtension, Result, Row};
use serde::Serialize;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS measurement (
  id INTEGER PRIMARY KEY, host TEXT NOT NULL, ip TEXT NOT NULL, link INTEGER NOT NULL,
  began INTEGER NOT NULL, ended INTEGER NOT NULL, sent INTEGER NOT NULL, loss REAL NOT NULL, average REAL, trouble INTEGER NOT NULL, detail TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS measurement_began ON measurement (began);
CREATE TABLE IF NOT EXISTS minute (
  measurement INTEGER NOT NULL REFERENCES measurement ON DELETE CASCADE, at INTEGER NOT NULL,
  sent INTEGER NOT NULL, lost INTEGER NOT NULL, average REAL, worst REAL, state TEXT NOT NULL,
  PRIMARY KEY (measurement, at)
) WITHOUT ROWID;
";

/// One measurement in the list. All times are milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub id: i64,
    pub host: String,
    pub ip: String,
    /// How the first step was made; the program knows the meaning.
    pub link: u8,
    pub began: i64,
    pub ended: i64,
    pub sent: u32,
    /// In percent.
    pub loss: f32,
    pub average: Option<f32>,
    /// Minutes in which something was wrong.
    pub trouble: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Minute {
    pub at: i64,
    pub sent: u32,
    pub lost: u32,
    pub average: Option<f32>,
    pub worst: Option<f32>,
    pub state: String,
}

pub struct History(Mutex<Connection>);

fn entry(row: &Row) -> Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        host: row.get(1)?,
        ip: row.get(2)?,
        link: row.get(3)?,
        began: row.get(4)?,
        ended: row.get(5)?,
        sent: row.get(6)?,
        loss: row.get(7)?,
        average: row.get(8)?,
        trouble: row.get(9)?,
    })
}

const COLUMNS: &str = "id, host, ip, link, began, ended, sent, loss, average, trouble";

impl History {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        // The journal keeps the database intact if the power fails; at worst the last minute is missing.
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON;")?;
        if db.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))? == 1 {
            db.execute_batch("ALTER TABLE measurement RENAME COLUMN wireless TO link")?;
        }
        db.execute_batch(SCHEMA)?;
        db.pragma_update(None, "user_version", 2)?;
        Ok(Self(Mutex::new(db)))
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes a measurement for the first time (`id` 0) or again, together with a finished minute. Returns its id.
    pub fn save(&self, entry: &Entry, detail: &str, minute: Option<&Minute>) -> Result<i64> {
        let mut db = self.db();
        let change = db.transaction()?;
        let known = (entry.id != 0).then_some(entry.id);
        let id = change.query_row(
            "INSERT INTO measurement (id, host, ip, link, began, ended, sent, loss, average, trouble, detail) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (id) DO UPDATE SET ended = ?6, sent = ?7, loss = ?8, average = ?9, trouble = ?10, detail = ?11 RETURNING id",
            params![
                known,
                entry.host,
                entry.ip,
                entry.link,
                entry.began,
                entry.ended,
                entry.sent,
                entry.loss,
                entry.average,
                entry.trouble,
                detail
            ],
            |row| row.get(0),
        )?;
        if let Some(m) = minute {
            change.execute(
                "INSERT OR REPLACE INTO minute (measurement, at, sent, lost, average, worst, state) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, m.at, m.sent, m.lost, m.average, m.worst, m.state],
            )?;
        }
        change.commit()?;
        Ok(id)
    }

    /// The latest measurements before a point in time whose target contains `filter`.
    pub fn list(&self, filter: &str, before: i64, most: u32) -> Result<Vec<Entry>> {
        let db = self.db();
        let mut query = db.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM measurement WHERE began < ?1 AND (instr(host, ?2) OR instr(ip, ?2)) ORDER BY began DESC LIMIT ?3"
        ))?;
        let found = query.query_map(params![before, filter, most], entry)?.collect();
        found
    }

    /// Everything about one measurement: entry, table and minutes.
    pub fn get(&self, id: i64) -> Result<Option<(Entry, String, Vec<Minute>)>> {
        let db = self.db();
        let head = db
            .query_row(&format!("SELECT {COLUMNS}, detail FROM measurement WHERE id = ?1"), [id], |row| {
                Ok((entry(row)?, row.get(10)?))
            })
            .optional()?;
        let Some((entry, detail)) = head else { return Ok(None) };
        let mut query = db.prepare_cached("SELECT at, sent, lost, average, worst, state FROM minute WHERE measurement = ?1 ORDER BY at")?;
        let minutes = query
            .query_map([id], |row| {
                Ok(Minute {
                    at: row.get(0)?,
                    sent: row.get(1)?,
                    lost: row.get(2)?,
                    average: row.get(3)?,
                    worst: row.get(4)?,
                    state: row.get(5)?,
                })
            })?
            .collect::<Result<_>>()?;
        Ok(Some((entry, detail, minutes)))
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.db().execute("DELETE FROM measurement WHERE id = ?1", [id]).map(drop)
    }

    /// Removes everything that began before a point in time and gives the space back.
    pub fn clear(&self, before: i64) -> Result<()> {
        let db = self.db();
        if db.execute("DELETE FROM measurement WHERE began < ?1", [before])? > 0 {
            db.execute_batch("VACUUM")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(host: &str, began: i64) -> Entry {
        Entry {
            id: 0,
            host: host.into(),
            ip: "203.0.113.5".into(),
            link: 1,
            began,
            ended: began + 60_000,
            sent: 60,
            loss: 1.5,
            average: Some(12.5),
            trouble: 0,
        }
    }

    fn minute(at: i64, lost: u32) -> Minute {
        Minute {
            at,
            sent: 60,
            lost,
            average: Some(12.0),
            worst: None,
            state: "{}".into(),
        }
    }

    #[test]
    fn takes_over_an_older_file() {
        let path = std::env::temp_dir().join(format!("glowping-old-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let old = Connection::open(&path).unwrap();
        old.execute_batch(&SCHEMA.replace("link INTEGER", "wireless INTEGER")).unwrap();
        old.execute_batch("INSERT INTO measurement VALUES (1, 'github.com', '203.0.113.5', 1, 5, 6, 7, 0, NULL, 0, ''); PRAGMA user_version = 1")
            .unwrap();
        drop(old);
        for _ in 0..2 {
            let history = History::open(&path).unwrap();
            assert_eq!(history.list("", i64::MAX, 10).unwrap()[0].link, 1);
        }
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }

    #[test]
    fn keeps_measurements_with_their_minutes() {
        let path = std::env::temp_dir().join(format!("glowping-history-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let history = History::open(&path).unwrap();
        let mut first = sample("github.com", 1_000_000);
        first.id = history.save(&first, "[1]", Some(&minute(1_000_000, 0))).unwrap();
        // The same measurement goes on.
        first.ended += 60_000;
        first.trouble = 1;
        assert_eq!(history.save(&first, "[2]", Some(&minute(1_060_000, 9))).unwrap(), first.id);
        let second = history.save(&sample("heise.de", 2_000_000), "", None).unwrap();
        drop(history);

        let history = History::open(&path).unwrap();
        assert_eq!(
            history.get(first.id).unwrap(),
            Some((first.clone(), "[2]".into(), vec![minute(1_000_000, 0), minute(1_060_000, 9)]))
        );
        let hosts = |filter, before| history.list(filter, before, 10).unwrap().into_iter().map(|entry| entry.host).collect::<Vec<_>>();
        assert_eq!(hosts("", i64::MAX), ["heise.de", "github.com"]);
        assert_eq!(hosts("git", i64::MAX), ["github.com"]);
        assert_eq!(hosts("203.0.113", 2_000_000), ["github.com"]);
        assert!(hosts("%", i64::MAX).is_empty());

        history.delete(second).unwrap();
        history.clear(1_000_001).unwrap();
        assert!(hosts("", i64::MAX).is_empty());
        assert_eq!(
            history.db().query_row("SELECT count(*) FROM minute", [], |row| row.get::<_, u32>(0)).unwrap(),
            0,
            "minutes go with their measurement"
        );
        drop(history);
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", path.display()));
        }
    }
}
