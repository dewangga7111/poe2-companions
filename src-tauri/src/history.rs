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
-- passive allocations in log order; rowid keeps the order within one second
CREATE TABLE IF NOT EXISTS passive_events (
    at TEXT NOT NULL,
    character TEXT NOT NULL,
    class TEXT NOT NULL,
    level INTEGER,
    node_id TEXT NOT NULL,
    name TEXT NOT NULL,
    allocated INTEGER NOT NULL,
    PRIMARY KEY (at, node_id, allocated)
);
-- time per campaign act per character; seconds only grow (a shorter log backlog
-- must not shrink a time recorded earlier)
CREATE TABLE IF NOT EXISTS act_times (
    character TEXT NOT NULL,
    act INTEGER NOT NULL,
    first_entered TEXT NOT NULL,
    level_at_entry INTEGER,
    seconds INTEGER NOT NULL,
    PRIMARY KEY (character, act, first_entered)
);
-- skills and passives of an account character, the newest look at each level
CREATE TABLE IF NOT EXISTS character_snapshots (
    character TEXT NOT NULL,
    level INTEGER NOT NULL,
    taken_at TEXT NOT NULL,
    skills TEXT NOT NULL,
    passives TEXT NOT NULL,
    PRIMARY KEY (character, level)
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

/// One passive change, with the character as the session knew it at that line.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PassiveRow {
    pub at: String,
    /// Empty when the log had not named the character yet.
    #[serde(skip)]
    pub character: String,
    #[serde(skip)]
    pub class: String,
    pub level: Option<u32>,
    pub node_id: String,
    pub name: String,
    pub allocated: bool,
}

impl PassiveRow {
    /// Call after `session` applied `line`.
    pub fn from_line(line: &LogLine, session: &Session) -> Option<Self> {
        let (id, name, allocated) = match &line.event {
            Some(LogEvent::PassiveAllocated { id, name }) => (id, name, true),
            Some(LogEvent::PassiveUnallocated { id, name }) => (id, name, false),
            _ => return None,
        };
        let c = session.character.as_ref();
        Some(Self {
            at: ts(line.timestamp),
            character: c.map(|c| c.name.clone()).unwrap_or_default(),
            class: c.map(|c| c.class.clone()).unwrap_or_default(),
            level: c.map(|c| c.level),
            node_id: id.clone(),
            name: name.clone(),
            allocated,
        })
    }
}

/// A skill gem with the support gems socketed in it.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct SkillSetup {
    pub name: String,
    pub supports: Vec<String>,
}

/// Skills and passive tree of an account character at one level.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CharacterSnapshot {
    pub level: u32,
    /// `YYYY-MM-DD HH:MM:SS`, local time.
    pub taken_at: String,
    pub skills: Vec<SkillSetup>,
    /// Allocated node hashes.
    pub passives: Vec<u32>,
}

/// Loot value entered for one map run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapLoot {
    /// `YYYY-MM-DD HH:MM:SS`, as stored.
    pub started_at: String,
    pub area_id: String,
    /// Exalted orbs.
    pub loot: f64,
}

/// Personal best for one act.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActBest {
    pub act: u32,
    pub seconds: i64,
    pub character: String,
}

/// Passive changes of one character, oldest first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PassiveTimeline {
    pub character: String,
    pub class: String,
    pub events: Vec<PassiveRow>,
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
        // columns added after the first release
        let has = |table: &str, column: &str| -> rusqlite::Result<bool> {
            let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
            let names = stmt.query_map([], |r| r.get::<_, String>(1))?;
            for n in names {
                if n? == column {
                    return Ok(true);
                }
            }
            Ok(false)
        };
        if !has("map_runs", "loot")? {
            conn.execute_batch("ALTER TABLE map_runs ADD COLUMN loot REAL")?;
        }
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Record what a batch of lines added. Call after `session` has applied them.
    pub fn record(
        &self,
        lines: &[LogLine],
        session: &Session,
        passives: &[PassiveRow],
    ) -> rusqlite::Result<()> {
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

            let mut add_passive = tx.prepare_cached(
                "INSERT OR IGNORE INTO passive_events
                 (at, character, class, level, node_id, name, allocated)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for p in passives {
                add_passive.execute(params![
                    p.at,
                    p.character,
                    p.class,
                    p.level,
                    p.node_id,
                    p.name,
                    p.allocated
                ])?;
            }

            if let Some(c) = &session.character {
                let mut add_act = tx.prepare_cached(
                    "INSERT INTO act_times (character, act, first_entered, level_at_entry, seconds)
                     VALUES (?1, ?2, ?3, ?4, ?5)
                     ON CONFLICT (character, act, first_entered)
                     DO UPDATE SET seconds = MAX(seconds, excluded.seconds)",
                )?;
                for a in &session.acts {
                    add_act.execute(params![
                        c.name,
                        a.act,
                        ts(a.first_entered),
                        a.character_level_at_entry,
                        a.seconds
                    ])?;
                }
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

    /// Every character's passive changes, the most recently active character first.
    pub fn passive_timelines(&self) -> rusqlite::Result<Vec<PassiveTimeline>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT at, character, class, level, node_id, name, allocated
             FROM passive_events ORDER BY at, rowid",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PassiveRow {
                at: r.get(0)?,
                character: r.get(1)?,
                class: r.get(2)?,
                level: r.get(3)?,
                node_id: r.get(4)?,
                name: r.get(5)?,
                allocated: r.get(6)?,
            })
        })?;
        let mut out: Vec<PassiveTimeline> = Vec::new();
        for row in rows {
            let row = row?;
            match out.iter_mut().find(|t| t.character == row.character) {
                Some(t) => {
                    if !row.class.is_empty() {
                        t.class.clone_from(&row.class);
                    }
                    t.events.push(row);
                }
                None => out.push(PassiveTimeline {
                    character: row.character.clone(),
                    class: row.class.clone(),
                    events: vec![row],
                }),
            }
        }
        out.sort_by(|a, b| {
            b.events
                .last()
                .map(|e| &e.at)
                .cmp(&a.events.last().map(|e| &e.at))
        });
        Ok(out)
    }

    /// Keep the latest look at a character for its current level.
    pub fn save_snapshot(&self, character: &str, s: &CharacterSnapshot) -> rusqlite::Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO character_snapshots (character, level, taken_at, skills, passives)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (character, level) DO UPDATE SET
                 taken_at = excluded.taken_at, skills = excluded.skills, passives = excluded.passives",
            params![
                character,
                s.level,
                s.taken_at,
                serde_json::to_string(&s.skills).unwrap_or_default(),
                serde_json::to_string(&s.passives).unwrap_or_default(),
            ],
        )?;
        Ok(())
    }

    /// Snapshots of one character, lowest level first.
    pub fn snapshots(&self, character: &str) -> rusqlite::Result<Vec<CharacterSnapshot>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT level, taken_at, skills, passives FROM character_snapshots
             WHERE character = ?1 ORDER BY level",
        )?;
        let rows = stmt.query_map([character], |r| {
            let skills: String = r.get(2)?;
            let passives: String = r.get(3)?;
            Ok(CharacterSnapshot {
                level: r.get(0)?,
                taken_at: r.get(1)?,
                skills: serde_json::from_str(&skills).unwrap_or_default(),
                passives: serde_json::from_str(&passives).unwrap_or_default(),
            })
        })?;
        rows.collect()
    }

    /// Loot value of a finished map run, in exalted orbs; `None` clears it.
    /// Returns false when the run is not in the history (yet).
    pub fn set_map_loot(
        &self,
        started_at: &str,
        area_id: &str,
        loot: Option<f64>,
    ) -> rusqlite::Result<bool> {
        let conn = self.conn.lock().unwrap();
        let n = conn.execute(
            "UPDATE map_runs SET loot = ?3 WHERE started_at = ?1 AND area_id = ?2",
            params![started_at, area_id, loot],
        )?;
        Ok(n > 0)
    }

    /// Every run with a loot value.
    pub fn map_loot(&self) -> rusqlite::Result<Vec<MapLoot>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT started_at, area_id, loot FROM map_runs WHERE loot IS NOT NULL ORDER BY started_at",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(MapLoot {
                started_at: r.get(0)?,
                area_id: r.get(1)?,
                loot: r.get(2)?,
            })
        })?;
        rows.collect()
    }

    /// Fastest time per act among acts that were finished (the character went on
    /// to a later act).
    pub fn act_bests(&self) -> rusqlite::Result<Vec<ActBest>> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn.prepare(
            "SELECT a.act, a.seconds, a.character FROM act_times a
             WHERE EXISTS (SELECT 1 FROM act_times b
                           WHERE b.character = a.character AND b.act > a.act)
             ORDER BY a.act, a.seconds",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ActBest {
                act: r.get(0)?,
                seconds: r.get(1)?,
                character: r.get(2)?,
            })
        })?;
        let mut out: Vec<ActBest> = Vec::new();
        for row in rows {
            let row = row?;
            // rows come fastest first within each act
            if out.last().is_none_or(|b| b.act != row.act) {
                out.push(row);
            }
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

/// The session writes times as `2026-12-14T10:00:00`; the table as `2026-12-14 10:00:00`.
fn stored_time(t: &str) -> String {
    t.replacen('T', " ", 1).chars().take(19).collect()
}

#[tauri::command]
pub fn set_map_loot(
    state: State<HistoryState>,
    started_at: String,
    area_id: String,
    loot: Option<f64>,
) -> Result<(), String> {
    let h = state
        .0
        .as_ref()
        .ok_or("Database riwayat tidak bisa dibuka.")?;
    let loot = loot.filter(|v| v.is_finite() && *v >= 0.0);
    if h.set_map_loot(&stored_time(&started_at), &area_id, loot)
        .map_err(|e| e.to_string())?
    {
        Ok(())
    } else {
        Err("Run ini belum tersimpan di riwayat.".into())
    }
}

#[tauri::command]
pub fn character_snapshots(
    state: State<HistoryState>,
    character: String,
) -> Result<Vec<CharacterSnapshot>, String> {
    let h = state
        .0
        .as_ref()
        .ok_or("Database riwayat tidak bisa dibuka.")?;
    h.snapshots(&character).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn map_loot(state: State<HistoryState>) -> Result<Vec<MapLoot>, String> {
    let h = state
        .0
        .as_ref()
        .ok_or("Database riwayat tidak bisa dibuka.")?;
    h.map_loot().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn act_bests(state: State<HistoryState>) -> Result<Vec<ActBest>, String> {
    let h = state
        .0
        .as_ref()
        .ok_or("Database riwayat tidak bisa dibuka.")?;
    h.act_bests().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn passive_timelines(state: State<HistoryState>) -> Result<Vec<PassiveTimeline>, String> {
    let h = state
        .0
        .as_ref()
        .ok_or("Database riwayat tidak bisa dibuka.")?;
    h.passive_timelines().map_err(|e| e.to_string())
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
        h.record(&ls, &session, &[]).unwrap();
        h.record(&ls, &session, &[]).unwrap();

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
        h.record(&ls, &session, &[]).unwrap();
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let days = h.days(d("2026-12-13"), d("2026-12-15")).unwrap();
        assert_eq!(days.len(), 3);
        assert_eq!(days[0].active_minutes, 0);
        assert_eq!(days[1].maps, 1);
        assert_eq!(days[1].deaths, 1);
        assert_eq!(days[1].level_ups, 1);
        assert_eq!(days[2].level_ups, 1);
    }

    #[test]
    fn passive_events_keep_order_and_character() {
        let h = History::in_memory().unwrap();
        let ls = lines(&[
            "2026/12/14 10:00:00 1 a [INFO Client 1] Successfully allocated passive skill id: early, name: Early",
            "2026/12/14 10:00:01 1 a [INFO Client 1] : Hero (Mercenary) is now level 5",
            "2026/12/14 10:00:02 1 a [INFO Client 1] Successfully allocated passive skill id: b, name: B",
            "2026/12/14 10:00:02 1 a [INFO Client 1] Successfully allocated passive skill id: a, name: A",
            "2026/12/14 10:00:02 1 a [INFO Client 1] Successfully allocated passive skill id: a, name: A",
            "2026/12/14 10:00:03 1 a [INFO Client 1] : Hero (Mercenary) is now level 6",
            "2026/12/14 10:00:04 1 a [INFO Client 1] Successfully unallocated passive skill id: b, name: B",
        ]);
        let mut session = Session::default();
        let mut rows = Vec::new();
        for l in &ls {
            session.apply(l);
            rows.extend(PassiveRow::from_line(l, &session));
        }
        h.record(&ls, &session, &rows).unwrap();
        h.record(&ls, &session, &rows).unwrap();

        let t = h.passive_timelines().unwrap();
        assert_eq!(t.len(), 2);
        let hero = &t[0];
        assert_eq!(hero.character, "Hero");
        assert_eq!(hero.class, "Mercenary");
        let got: Vec<_> = hero
            .events
            .iter()
            .map(|e| (e.node_id.as_str(), e.level, e.allocated))
            .collect();
        assert_eq!(
            got,
            [
                ("b", Some(5), true),
                ("a", Some(5), true),
                ("b", Some(6), false)
            ]
        );
        assert_eq!(t[1].character, "", "a passive before the log named anyone");
    }

    fn act_lines(name: &str, day: u32, act2_after: u32) -> Vec<LogLine> {
        let t = |m: u32| format!("2026/12/{day:02} 10:{m:02}:00 1 a");
        lines(&[
            &format!("{} [INFO Client 1] : {name} (Monk) is now level 2", t(0)),
            &format!(
                "{} [DEBUG Client 1] Generating level 1 area \"G1_1\" with seed 1",
                t(0)
            ),
            &format!(
                "{} [INFO Client 1] [SCENE] Set Source [The Riverbank]",
                t(0)
            ),
            &format!(
                "{} [DEBUG Client 1] Generating level 15 area \"G2_1\" with seed 1",
                t(act2_after)
            ),
            &format!(
                "{} [INFO Client 1] [SCENE] Set Source [Vastiri Outskirts]",
                t(act2_after)
            ),
            &format!(
                "{} [INFO Client 1] : {name} (Monk) is now level 16",
                t(act2_after + 5)
            ),
        ])
    }

    fn record_all(h: &History, ls: &[LogLine]) {
        let mut session = Session::default();
        for l in ls {
            session.apply(l);
        }
        h.record(ls, &session, &[]).unwrap();
    }

    #[test]
    fn act_bests_use_finished_acts_only() {
        let h = History::in_memory().unwrap();
        record_all(&h, &act_lines("Slow", 14, 40));
        record_all(&h, &act_lines("Fast", 15, 30));
        // reading a shorter backlog later must not lower a recorded time
        record_all(&h, &act_lines("Fast", 15, 30)[3..]);

        let bests = h.act_bests().unwrap();
        assert_eq!(bests.len(), 1, "act 2 is still in progress for both");
        assert_eq!(bests[0].act, 1);
        assert_eq!(bests[0].character, "Fast");
        assert_eq!(bests[0].seconds, 30 * 60);
    }

    #[test]
    fn loot_is_set_on_finished_runs_and_survives_rereading() {
        let h = History::in_memory().unwrap();
        let ls = sample();
        record_all(&h, &ls);
        assert!(
            h.set_map_loot("2026-12-14 10:00:11", "MapSpiderWoods", Some(12.5))
                .unwrap()
        );
        assert!(
            !h.set_map_loot("2026-12-14 10:05:01", "MapRiverside", Some(1.0))
                .unwrap(),
            "the run in progress is not stored yet"
        );
        record_all(&h, &ls);
        let loot = h.map_loot().unwrap();
        assert_eq!(loot.len(), 1);
        assert_eq!(loot[0].loot, 12.5);

        h.set_map_loot("2026-12-14 10:00:11", "MapSpiderWoods", None)
            .unwrap();
        assert!(h.map_loot().unwrap().is_empty());
        assert_eq!(stored_time("2026-12-14T10:00:11"), "2026-12-14 10:00:11");
    }

    #[test]
    fn old_database_gets_the_loot_column() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE map_runs (started_at TEXT NOT NULL, area_id TEXT NOT NULL, name TEXT NOT NULL,
             area_level INTEGER NOT NULL, seconds INTEGER NOT NULL, entries INTEGER NOT NULL,
             deaths INTEGER NOT NULL, character TEXT, PRIMARY KEY (started_at, area_id));",
        )
        .unwrap();
        let h = History::with(conn).unwrap();
        assert!(h.map_loot().unwrap().is_empty());
    }

    #[test]
    fn snapshots_keep_the_latest_per_level() {
        let h = History::in_memory().unwrap();
        let snap = |level, at: &str, skill: &str| CharacterSnapshot {
            level,
            taken_at: at.into(),
            skills: vec![SkillSetup {
                name: skill.into(),
                supports: vec!["Martial Tempo".into()],
            }],
            passives: vec![1, 2, 3],
        };
        h.save_snapshot("Hero", &snap(20, "2026-12-14 10:00:00", "Falling Thunder"))
            .unwrap();
        h.save_snapshot(
            "Hero",
            &snap(12, "2026-12-13 10:00:00", "Quarterstaff Strike"),
        )
        .unwrap();
        h.save_snapshot("Hero", &snap(20, "2026-12-14 11:00:00", "Tempest Bell"))
            .unwrap();
        h.save_snapshot("Other", &snap(5, "2026-12-14 11:00:00", "X"))
            .unwrap();

        let got = h.snapshots("Hero").unwrap();
        assert_eq!(got.iter().map(|s| s.level).collect::<Vec<_>>(), [12, 20]);
        assert_eq!(got[1].skills[0].name, "Tempest Bell");
        assert_eq!(got[1].skills[0].supports, ["Martial Tempo"]);
        assert_eq!(got[1].passives, [1, 2, 3]);
    }
}
