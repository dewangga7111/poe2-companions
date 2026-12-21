//! Long-term history in SQLite: map runs, level ups, deaths and active minutes,
//! taken from the log as it is read. `Client.txt` gets cleared or rotated; this
//! keeps the numbers for the dashboard.
//!
//! Every insert is `OR IGNORE` on a natural key, so reading the same log lines
//! again (the backlog at every start) adds nothing twice.

use std::{collections::BTreeSet, path::Path, sync::Mutex};

use chrono::{Duration, NaiveDate};
use poe_log::{LogEvent, LogLine, Session};
use rusqlite::{Connection, params};
use serde::Serialize;
use tauri::State;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS map_runs (
    started_at TEXT NOT NULL,
    area_id TEXT NOT NULL,
    name TEXT NOT NULL,
    area_level INTEGER NOT NULL,
    seconds INTEGER NOT NULL,
    entries INTEGER NOT NULL,
    deaths INTEGER NOT NULL,
    character TEXT,
    PRIMARY KEY (started_at, area_id)
);
CREATE TABLE IF NOT EXISTS level_ups (
    at TEXT NOT NULL,
    character TEXT NOT NULL,
    class TEXT NOT NULL,
    level INTEGER NOT NULL,
    PRIMARY KEY (at, character, level)
);
CREATE TABLE IF NOT EXISTS deaths (
    at TEXT NOT NULL,
    area TEXT,
    area_level INTEGER,
    character_level INTEGER,
    PRIMARY KEY (at)
);
-- minutes (YYYY-MM-DD HH:MM) in which the log wrote anything
CREATE TABLE IF NOT EXISTS activity (
    minute TEXT PRIMARY KEY
);
";

pub struct History {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DayStats {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub active_minutes: u32,
    pub maps: u32,
    pub map_seconds: i64,
    pub deaths: u32,
    pub level_ups: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Totals {
    pub active_minutes: u32,
    pub maps: u32,
    pub map_seconds: i64,
    pub deaths: u32,
    pub first_day: Option<String>,
}

fn ts(t: chrono::NaiveDateTime) -> String {
    t.format("%Y-%m-%d %H:%M:%S").to_string()
}

impl History {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Self::with(Connection::open(path)?)
    }

    #[cfg(test)]
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(conn: Connection) -> rusqlite::Result<Self> {
        conn.execute_batch(SCHEMA)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Record what a batch of lines added. Call after `session` has applied them.
    pub fn record(&self, lines: &[LogLine], session: &Session) -> rusqlite::Result<()> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn.transaction()?;
        {
            let minutes: BTreeSet<String> = lines
                .iter()
                .map(|l| l.timestamp.format("%Y-%m-%d %H:%M").to_string())
                .collect();
            let mut add_minute =
                tx.prepare_cached("INSERT OR IGNORE INTO activity (minute) VALUES (?1)")?;
            for m in minutes {
                add_minute.execute([m])?;
            }

            let mut add_level = tx.prepare_cached(
                "INSERT OR IGNORE INTO level_ups (at, character, class, level) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for l in lines {
                if let Some(LogEvent::LevelUp {
                    character,
                    class,
                    level,
                }) = &l.event
                {
                    add_level.execute(params![ts(l.timestamp), character, class, level])?;
                }
            }

            // the session already keeps only the player's own deaths
            let mut add_death = tx.prepare_cached(
                "INSERT OR IGNORE INTO deaths (at, area, area_level, character_level) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for d in &session.death_log {
                add_death.execute(params![ts(d.at), d.area, d.area_level, d.character_level])?;
            }

            let character = session.character.as_ref().map(|c| c.name.clone());
            let mut add_map = tx.prepare_cached(
                "INSERT OR IGNORE INTO map_runs
                 (started_at, area_id, name, area_level, seconds, entries, deaths, character)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for r in &session.maps {
                add_map.execute(params![
                    ts(r.started_at),
                    r.area_id,
                    r.name,
                    r.area_level,
                    r.seconds,
                    r.entries,
                    r.deaths,
                    character
                ])?;
            }
        }
        tx.commit()
    }

    /// One row per day from `from` to `to` inclusive, days without data included.
    pub fn days(&self, from: NaiveDate, to: NaiveDate) -> rusqlite::Result<Vec<DayStats>> {
        let conn = self.conn.lock().unwrap();
        let count = |sql: &str, day: &str| -> rusqlite::Result<(u32, i64)> {
            conn.query_row(sql, [day], |r| {
                Ok((r.get(0)?, r.get::<_, Option<i64>>(1)?.unwrap_or(0)))
            })
        };
        let mut out = Vec::new();
        let mut d = from;
        while d <= to {
            let day = d.format("%Y-%m-%d").to_string();
            let like = format!("{day}%");
            let (active_minutes, _) = count(
                "SELECT COUNT(*), 0 FROM activity WHERE minute LIKE ?1",
                &like,
            )?;
            let (maps, map_seconds) = count(
                "SELECT COUNT(*), SUM(seconds) FROM map_runs WHERE started_at LIKE ?1",
                &like,
            )?;
            let (deaths, _) = count("SELECT COUNT(*), 0 FROM deaths WHERE at LIKE ?1", &like)?;
            let (level_ups, _) =
                count("SELECT COUNT(*), 0 FROM level_ups WHERE at LIKE ?1", &like)?;
            out.push(DayStats {
                day,
                active_minutes,
                maps,
                map_seconds,
                deaths,
                level_ups,
            });
            d += Duration::days(1);
        }
        Ok(out)
    }

    pub fn totals(&self) -> rusqlite::Result<Totals> {
        let conn = self.conn.lock().unwrap();
        let one = |sql: &str| conn.query_row(sql, [], |r| r.get::<_, i64>(0));
        Ok(Totals {
            active_minutes: one("SELECT COUNT(*) FROM activity")? as u32,
            maps: one("SELECT COUNT(*) FROM map_runs")? as u32,
            map_seconds: one("SELECT COALESCE(SUM(seconds), 0) FROM map_runs")?,
            deaths: one("SELECT COUNT(*) FROM deaths")? as u32,
            first_day: conn.query_row(
                "SELECT substr(MIN(minute), 1, 10) FROM activity",
                [],
                |r| r.get(0),
            )?,
        })
    }
}

/// History state; `None` when the database could not be opened (the app still runs).
pub struct HistoryState(pub Option<History>);

#[derive(Debug, Clone, Serialize)]
pub struct HistoryView {
    pub days: Vec<DayStats>,
    pub totals: Totals,
}

/// The last `days` days up to today.
#[tauri::command]
pub fn history(state: State<HistoryState>, days: u32) -> Result<HistoryView, String> {
    let h = state
        .0
        .as_ref()
        .ok_or("Database riwayat tidak bisa dibuka.")?;
    let to = chrono::Local::now().date_naive();
    let from = to - Duration::days(i64::from(days.clamp(1, 366)) - 1);
    Ok(HistoryView {
        days: h.days(from, to).map_err(|e| e.to_string())?,
        totals: h.totals().map_err(|e| e.to_string())?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use poe_log::parse_line;

    fn lines(raw: &[&str]) -> Vec<LogLine> {
        raw.iter().map(|l| parse_line(l).unwrap()).collect()
    }

    fn sample() -> Vec<LogLine> {
        lines(&[
            "2026/12/14 10:00:00 1 a [INFO Client 1] : Hero (Mercenary) is now level 70",
            "2026/12/14 10:00:10 1 a [DEBUG Client 1] Generating level 65 area \"MapSpiderWoods\" with seed 1",
            "2026/12/14 10:00:11 1 a [INFO Client 1] [SCENE] Set Source [Spider Woods]",
            "2026/12/14 10:03:00 1 a [INFO Client 1] : Hero has been slain.",
            "2026/12/14 10:05:00 1 a [DEBUG Client 1] Generating level 66 area \"MapRiverside\" with seed 2",
            "2026/12/14 10:05:01 1 a [INFO Client 1] [SCENE] Set Source [Riverside]",
            "2026/12/15 09:00:00 1 a [INFO Client 1] : Hero (Mercenary) is now level 71",
        ])
    }

    #[test]
    fn records_once_even_when_lines_are_read_again() {
        let h = History::in_memory().unwrap();
        let ls = sample();
        let mut session = Session::default();
        for l in &ls {
            session.apply(l);
        }
        h.record(&ls, &session).unwrap();
        h.record(&ls, &session).unwrap();

        let t = h.totals().unwrap();
        assert_eq!(t.maps, 1, "only the finished map");
        assert_eq!(t.deaths, 1);
        // 10:00, 10:03, 10:05 on the 14th and 09:00 on the 15th
        assert_eq!(t.active_minutes, 4);
        assert_eq!(t.first_day.as_deref(), Some("2026-12-14"));
        // from entering at 10:00:11 to the next map at 10:05:01
        assert_eq!(t.map_seconds, 290);
    }

    #[test]
    fn days_include_empty_days() {
        let h = History::in_memory().unwrap();
        let ls = sample();
        let mut session = Session::default();
        for l in &ls {
            session.apply(l);
        }
        h.record(&ls, &session).unwrap();
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let days = h.days(d("2026-12-13"), d("2026-12-15")).unwrap();
        assert_eq!(days.len(), 3);
        assert_eq!(days[0].active_minutes, 0);
        assert_eq!(days[1].maps, 1);
        assert_eq!(days[1].deaths, 1);
        assert_eq!(days[1].level_ups, 1);
        assert_eq!(days[2].level_ups, 1);
    }
}
