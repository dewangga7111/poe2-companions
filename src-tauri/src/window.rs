//! Main window: create it off the game monitor without taking focus, remember where
//! the user puts it, and let the UI move it between monitors.

use std::{
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::{
    AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

use crate::{
    placement::{self, MonitorInfo, Placement, Rect},
    settings::{self, Settings},
};

pub const MAIN: &str = "main";
const MIN_SIZE: (f64, f64) = (900.0, 600.0);
/// Moving a window fires many events; write the settings file at most this often.
const SAVE_EVERY: Duration = Duration::from_millis(500);

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    last_save: Mutex<Instant>,
}

impl AppState {
    pub fn new(settings: Settings, settings_path: PathBuf) -> Self {
        Self {
            settings: Mutex::new(settings),
            settings_path,
            last_save: Mutex::new(Instant::now()),
        }
    }

    pub(crate) fn save(&self, settings: &Settings) {
        if let Err(e) = settings::save(&self.settings_path, settings) {
            eprintln!("failed to save settings: {e}");
        }
        *self.last_save.lock().unwrap() = Instant::now();
    }
}

fn monitor_info(i: usize, m: &Monitor, primary: Option<&str>) -> MonitorInfo {
    let name = m
        .name()
        .cloned()
        .unwrap_or_else(|| format!("Monitor {}", i + 1));
    let (pos, size) = (m.position(), m.size());
    MonitorInfo {
        primary: primary == Some(name.as_str()),
        name,
        rect: Rect {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
        },
        scale: m.scale_factor(),
    }
}

fn monitors(app: &AppHandle) -> Vec<MonitorInfo> {
    let primary = app
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, m)| monitor_info(i, m, primary.as_deref()))
        .collect()
}

/// Build the main window directly at its target spot. It is created unfocused, so it
/// never pulls focus away from the game.
pub fn create_main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let state = app.state::<AppState>();
    let target = {
        let s = state.settings.lock().unwrap();
        placement::choose(
            &monitors(app),
            s.window.start_monitor.as_deref(),
            s.window.last_rect.as_ref(),
        )
    };

    let mut builder = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::default())
        .title("PoE2 Companion")
        .min_inner_size(MIN_SIZE.0, MIN_SIZE.1)
        .focused(false);
    builder = match &target {
        Some(p) => {
            let (x, y, w, h) = p.logical();
            builder.position(x, y).inner_size(w, h)
        }
        None => builder.inner_size(placement::DEFAULT_SIZE.0, placement::DEFAULT_SIZE.1),
    };
    let window = builder.build()?;

    let handle = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => remember_rect(&handle, false),
        WindowEvent::CloseRequested { api, .. } => {
            remember_rect(&handle, true);
            let to_tray = handle
                .state::<AppState>()
                .settings
                .lock()
                .unwrap()
                .window
                .close_to_tray;
            if to_tray {
                api.prevent_close();
                let _ = handle.hide();
            }
        }
        _ => {}
    });
    Ok(window)
}

fn current_rect(window: &WebviewWindow) -> Option<Rect> {
    // Minimized windows report a parking position far off-screen; don't store it.
    if window.is_minimized().unwrap_or(false) || window.is_maximized().unwrap_or(false) {
        return None;
    }
    let pos = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(Rect {
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}

/// Save the window position now (used before quitting from the tray).
pub fn save_position(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        remember_rect(&window, true);
    }
}

fn remember_rect(window: &WebviewWindow, force: bool) {
    let state = window.state::<AppState>();
    let Some(rect) = current_rect(window) else {
        return;
    };
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        if s.window.last_rect == Some(rect) {
            return;
        }
        s.window.last_rect = Some(rect);
        s.clone()
    };
    if force || state.last_save.lock().unwrap().elapsed() >= SAVE_EVERY {
        state.save(&snapshot);
    }
}

fn apply(window: &WebviewWindow, p: &Placement) -> tauri::Result<()> {
    // Position first: crossing to a monitor with another DPI rescales the window,
    // so the size is set after the move.
    window.set_position(PhysicalPosition::new(p.rect.x, p.rect.y))?;
    window.set_size(PhysicalSize::new(p.rect.width, p.rect.height))?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct MonitorView {
    #[serde(flatten)]
    pub info: MonitorInfo,
    /// The main window is on this monitor now.
    pub current: bool,
}

#[derive(Debug, Serialize)]
pub struct WindowSettingsView {
    pub close_to_tray: bool,
    pub start_monitor: Option<String>,
    /// Monitor used when `start_monitor` is not set.
    pub auto_monitor: Option<String>,
}

#[tauri::command]
pub fn list_monitors(window: WebviewWindow) -> Vec<MonitorView> {
    let current = window
        .current_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    monitors(window.app_handle())
        .into_iter()
        .map(|info| MonitorView {
            current: current.as_deref() == Some(info.name.as_str()),
            info,
        })
        .collect()
}

#[tauri::command]
pub fn move_to_monitor(window: WebviewWindow, name: String) -> Result<(), String> {
    let all = monitors(window.app_handle());
    let m = all
        .iter()
        .find(|m| m.name == name)
        .ok_or_else(|| format!("monitor not found: {name}"))?;
    apply(&window, &placement::centered_on(m)).map_err(|e| e.to_string())?;
    remember_rect(&window, true);
    Ok(())
}

#[tauri::command]
pub fn window_settings(app: AppHandle, state: State<AppState>) -> WindowSettingsView {
    let all = monitors(&app);
    let s = state.settings.lock().unwrap();
    WindowSettingsView {
        close_to_tray: s.window.close_to_tray,
        start_monitor: s.window.start_monitor.clone(),
        auto_monitor: placement::default_monitor(&all).map(|m| m.name.clone()),
    }
}

/// `None` switches back to automatic (largest non-primary monitor).
#[tauri::command]
pub fn set_start_monitor(state: State<AppState>, name: Option<String>) {
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        s.window.start_monitor = name;
        s.clone()
    };
    state.save(&snapshot);
}

#[tauri::command]
pub fn set_close_to_tray(state: State<AppState>, enabled: bool) {
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        s.window.close_to_tray = enabled;
        s.clone()
    };
    state.save(&snapshot);
}
