//! Watch the clipboard for item text copied in game (Ctrl+C / Ctrl+Alt+C).
//!
//! Windows tells us when the clipboard changes (no polling). Only text that looks
//! like a PoE item is kept; anything else is read, checked and dropped.

use std::{
    sync::Mutex,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use clipboard_master::{CallbackResult, ClipboardHandler, Master};
use poe_item::Item;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

pub const EVENT: &str = "item-copied";

#[derive(Debug, Clone, Serialize)]
pub struct CopiedItem {
    /// Unix time in milliseconds.
    pub at: u64,
    pub text: String,
    pub item: Item,
}

#[derive(Default)]
pub struct ItemState {
    last: Mutex<Option<CopiedItem>>,
    error: Mutex<Option<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemStatus {
    pub last: Option<CopiedItem>,
    /// The clipboard watcher could not start.
    pub error: Option<String>,
}

struct Handler {
    app: AppHandle,
}

impl Handler {
    /// The app that just copied may still hold the clipboard open: retry briefly.
    fn read_text() -> Option<String> {
        for attempt in 0..4 {
            if attempt > 0 {
                thread::sleep(Duration::from_millis(25));
            }
            if let Ok(mut cb) = arboard::Clipboard::new() {
                match cb.get_text() {
                    Ok(text) => return Some(text),
                    // not text (an image, files): nothing to do
                    Err(arboard::Error::ContentNotAvailable) => return None,
                    Err(_) => {}
                }
            }
        }
        None
    }
}

impl ClipboardHandler for Handler {
    fn on_clipboard_change(&mut self) -> CallbackResult {
        let Some(text) = Self::read_text() else {
            return CallbackResult::Next;
        };
        if !poe_item::looks_like_item(&text) {
            return CallbackResult::Next;
        }
        if let Ok(item) = poe_item::parse_item(&text) {
            let copied = CopiedItem {
                at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0),
                text,
                item,
            };
            *self.app.state::<ItemState>().last.lock().unwrap() = Some(copied.clone());
            let _ = self.app.emit(EVENT, copied);
        }
        CallbackResult::Next
    }

    fn on_clipboard_error(&mut self, error: std::io::Error) -> CallbackResult {
        eprintln!("clipboard watcher: {error}");
        CallbackResult::Next
    }
}

pub fn start(app: &AppHandle) {
    let app = app.clone();
    thread::Builder::new()
        .name("item-watch".into())
        .spawn(move || {
            let result = Master::new(Handler { app: app.clone() }).and_then(|mut m| m.run());
            if let Err(e) = result {
                *app.state::<ItemState>().error.lock().unwrap() =
                    Some(format!("Clipboard tidak bisa dipantau: {e}"));
            }
        })
        .expect("spawn item-watch thread");
}

#[tauri::command]
pub fn item_status(state: State<ItemState>) -> ItemStatus {
    ItemStatus {
        last: state.last.lock().unwrap().clone(),
        error: state.error.lock().unwrap().clone(),
    }
}

/// Parse pasted item text from the Price Check page (no clipboard involved).
#[tauri::command]
pub fn parse_item_text(text: String) -> Result<Item, String> {
    poe_item::parse_item(&text).map_err(|e| e.to_string())
}
