//! Global hotkey that shows or hides the main window from anywhere, also in game.
//!
//! A registered hotkey is taken by Windows before the game sees it, so it must not
//! be a key the game uses: a modifier is required.

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime, State, plugin::TauriPlugin};
use tauri_plugin_global_shortcut::{
    Builder, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

use crate::{tray, window::AppState};

pub const DEFAULT: &str = "Ctrl+Shift+F12";

/// Last registration error, shown on the settings page.
#[derive(Default)]
pub struct HotkeyState {
    error: Mutex<Option<String>>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct HotkeyStatus {
    /// Hotkey text as saved; empty = off.
    pub hotkey: String,
    pub error: Option<String>,
}

/// Empty text = no hotkey. Anything else must parse and include a modifier.
pub fn parse(text: &str) -> Result<Option<Shortcut>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let shortcut: Shortcut = text
        .parse()
        .map_err(|e| format!("Hotkey \"{text}\" tidak valid: {e}"))?;
    let any = Modifiers::SHIFT | Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if !shortcut.mods.intersects(any) {
        return Err(
            "Hotkey butuh Ctrl, Alt, Shift atau Win, supaya tidak mengambil tombol game.".into(),
        );
    }
    Ok(Some(shortcut))
}

pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new()
        .with_handler(|app, _shortcut, event| {
            // only one hotkey is registered, so any press means "toggle"
            if event.state() == ShortcutState::Pressed {
                tray::toggle_main(app);
            }
        })
        .build()
}

fn register<R: Runtime>(app: &AppHandle<R>, text: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    match parse(text)? {
        None => Ok(()),
        Some(s) => gs.register(s).map_err(|e| {
            format!(
                "Hotkey \"{}\" tidak bisa dipakai (mungkin dipakai app lain): {e}",
                text.trim()
            )
        }),
    }
}

/// Register the saved hotkey at startup. A failure is kept for the settings page.
pub fn start(app: &AppHandle) {
    let text = app
        .state::<AppState>()
        .settings
        .lock()
        .unwrap()
        .window
        .hotkey
        .clone();
    let error = register(app, &text).err();
    *app.state::<HotkeyState>().error.lock().unwrap() = error;
}

#[tauri::command]
pub fn hotkey_status(state: State<AppState>, hk: State<HotkeyState>) -> HotkeyStatus {
    HotkeyStatus {
        hotkey: state.settings.lock().unwrap().window.hotkey.clone(),
        error: hk.error.lock().unwrap().clone(),
    }
}

/// Switch to a new hotkey. On failure the old one stays active and nothing is saved.
#[tauri::command]
pub fn set_hotkey(
    app: AppHandle,
    state: State<AppState>,
    hk: State<HotkeyState>,
    hotkey: String,
) -> Result<HotkeyStatus, String> {
    let old = state.settings.lock().unwrap().window.hotkey.clone();
    if let Err(e) = register(&app, &hotkey) {
        let _ = register(&app, &old);
        return Err(e);
    }
    let hotkey = hotkey.trim().to_owned();
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        s.window.hotkey = hotkey.clone();
        s.clone()
    };
    state.save(&snapshot);
    *hk.error.lock().unwrap() = None;
    Ok(HotkeyStatus {
        hotkey,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_parses() {
        assert!(parse(DEFAULT).unwrap().is_some());
    }

    #[test]
    fn empty_means_off() {
        assert_eq!(parse("  ").unwrap(), None);
    }

    #[test]
    fn needs_a_modifier() {
        assert!(parse("F12").unwrap_err().contains("Ctrl"));
        assert!(parse("alt+Space").unwrap().is_some());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse("ctrl+banana").is_err());
    }
}
