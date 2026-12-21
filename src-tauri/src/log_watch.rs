//! Follow `Client.txt` on a background thread and push the session summary to the UI.

use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use poe_log::{Session, Tailer, Whisper, locate, parse_line};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{
    history::{HistoryState, PassiveRow},
    notify,
    window::AppState,
};

/// Read this much of the end of the log at start to restore character, area and feed.
const BACKLOG_BYTES: u64 = 2 * 1024 * 1024;
const POLL_EVERY: Duration = Duration::from_millis(250);
/// Frontend event carrying a [`LogStatus`].
pub const STATUS_EVENT: &str = "log-status";

#[derive(Default)]
pub struct LogState {
    inner: Mutex<Inner>,
    /// Bumped on every (re)start; a watcher thread stops when it no longer matches.
    generation: AtomicU64,
}

#[derive(Default)]
struct Inner {
    path: Option<PathBuf>,
    auto_detected: bool,
    error: Option<String>,
    session: Session,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogStatus {
    /// `None` when no log was configured or found.
    pub path: Option<String>,
    /// The path came from automatic detection, not from settings.
    pub auto_detected: bool,
    pub exists: bool,
    pub error: Option<String>,
    pub session: Session,
}

impl LogState {
    fn status(&self) -> LogStatus {
        let inner = self.inner.lock().unwrap();
        LogStatus {
            path: inner.path.as_ref().map(|p| p.display().to_string()),
            auto_detected: inner.auto_detected,
            exists: inner.path.as_ref().is_some_and(|p| p.exists()),
            error: inner.error.clone(),
            session: inner.session.clone(),
        }
    }
}

fn publish(app: &AppHandle) {
    let status = app.state::<LogState>().status();
    let _ = app.emit(STATUS_EVENT, status);
}

/// Start (or restart) watching the configured or detected log.
pub fn start(app: &AppHandle) {
    let state = app.state::<LogState>();
    let generation = state.generation.fetch_add(1, Ordering::SeqCst) + 1;

    let configured = app
        .state::<AppState>()
        .settings
        .lock()
        .unwrap()
        .log
        .client_txt
        .clone();
    let auto_detected = configured.is_none();
    let path = configured.or_else(locate::find);
    {
        let mut inner = state.inner.lock().unwrap();
        *inner = Inner {
            path: path.clone(),
            auto_detected,
            ..Inner::default()
        };
    }
    publish(app);

    let Some(path) = path else { return };
    let app = app.clone();
    thread::spawn(move || watch(app, path, generation));
}

fn watch(app: AppHandle, path: PathBuf, generation: u64) {
    let state = app.state::<LogState>();
    let mut tailer = Tailer::with_backlog(&path, BACKLOG_BYTES);
    // The first poll is history; only later whispers trigger notifications.
    let mut backlog = true;

    while state.generation.load(Ordering::SeqCst) == generation {
        let mut new_whispers = Vec::new();
        let (changed, afk, focused) = match tailer.poll() {
            Ok(lines) => {
                let mut inner = state.inner.lock().unwrap();
                let mut changed = inner.error.take().is_some();
                let whispers_before = inner.session.whispers.len();
                let newest_before = inner.session.whispers.back().cloned();
                let parsed: Vec<_> = lines.iter().filter_map(|l| parse_line(l)).collect();
                let mut passives = Vec::new();
                for line in &parsed {
                    changed |= line.event.is_some();
                    inner.session.apply(line);
                    passives.extend(PassiveRow::from_line(line, &inner.session));
                }
                if !parsed.is_empty()
                    && let Some(h) = &app.state::<HistoryState>().0
                    && let Err(e) = h.record(&parsed, &inner.session, &passives)
                {
                    eprintln!("history: {e}");
                }
                if !backlog {
                    new_whispers = added_since(&inner.session, whispers_before, newest_before);
                }
                (changed, inner.session.afk, inner.session.game_focused)
            }
            Err(e) => {
                let mut inner = state.inner.lock().unwrap();
                let msg = e.to_string();
                let changed = inner.error.as_deref() != Some(msg.as_str());
                inner.error = Some(msg);
                (changed, inner.session.afk, inner.session.game_focused)
            }
        };
        backlog = false;
        if changed {
            publish(&app);
        }
        if !new_whispers.is_empty() {
            notify::on_new_whispers(&app, &new_whispers, afk, focused);
        }
        thread::sleep(POLL_EVERY);
    }
}

/// Whispers appended to the bounded list since a snapshot of its length and last item.
fn added_since(
    session: &Session,
    len_before: usize,
    newest_before: Option<Whisper>,
) -> Vec<Whisper> {
    let list = &session.whispers;
    // The list may have dropped old entries; find where the previous newest sits now.
    let start = match newest_before {
        None => 0,
        Some(prev) => match list.iter().rposition(|w| *w == prev) {
            Some(i) => i + 1,
            None => len_before.min(list.len()),
        },
    };
    list.iter().skip(start).cloned().collect()
}

#[tauri::command]
pub fn log_status(state: State<LogState>) -> LogStatus {
    state.status()
}

/// `None` or an empty string switches back to automatic detection.
#[tauri::command]
pub fn set_log_path(app: AppHandle, path: Option<String>) -> LogStatus {
    let path = path
        .map(|p| p.trim().trim_matches('"').to_owned())
        .filter(|p| !p.is_empty())
        .map(PathBuf::from);
    let app_state = app.state::<AppState>();
    let snapshot = {
        let mut s = app_state.settings.lock().unwrap();
        s.log.client_txt = path;
        s.clone()
    };
    app_state.save(&snapshot);
    start(&app);
    app.state::<LogState>().status()
}
