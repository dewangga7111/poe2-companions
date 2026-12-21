//! User settings, stored as JSON in the app config directory.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    account::AccountSettings, notify::NotifySettings, placement::Rect, trade::TradeSettings,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub window: WindowSettings,
    pub log: LogSettings,
    pub notify: NotifySettings,
    pub trade: TradeSettings,
    pub account: AccountSettings,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogSettings {
    /// Path to `Client.txt`. `None` = detect automatically.
    pub client_txt: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    /// Monitor name to open on. `None` = automatic (largest non-primary monitor).
    pub start_monitor: Option<String>,
    /// Last outer position and inner size, physical pixels.
    pub last_rect: Option<Rect>,
    /// The close button hides the window to the tray instead of quitting.
    pub close_to_tray: bool,
    /// Global hotkey that shows or hides the window. Empty = off.
    pub hotkey: String,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            start_monitor: None,
            last_rect: None,
            close_to_tray: true,
            hotkey: crate::hotkey::DEFAULT.to_owned(),
        }
    }
}

/// Missing or broken file gives default settings: never block startup on config.
pub fn load(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Write to a temp file first, so a crash mid-write cannot corrupt the settings.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir()
            .join(format!("poe2-companion-test-{}", std::process::id()))
            .join(name)
    }

    #[test]
    fn missing_file_gives_defaults() {
        assert_eq!(load(&temp_path("nope.json")), Settings::default());
    }

    #[test]
    fn broken_file_gives_defaults() {
        let path = temp_path("broken.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{ not json").unwrap();
        assert_eq!(load(&path), Settings::default());
    }

    #[test]
    fn save_then_load_round_trips() {
        let path = temp_path("settings.json");
        let settings = Settings {
            window: WindowSettings {
                start_monitor: Some(r"\\.\DISPLAY3".into()),
                last_rect: Some(Rect {
                    x: -1800,
                    y: 100,
                    width: 1200,
                    height: 800,
                }),
                close_to_tray: false,
                hotkey: "Alt+Shift+P".into(),
            },
            log: LogSettings {
                client_txt: Some(
                    r"F:\SteamLibrary\steamapps\common\Path of Exile 2\logs\Client.txt".into(),
                ),
            },
            notify: NotifySettings {
                enabled: true,
                when: crate::notify::NotifyWhen::AfkOnly,
                discord_webhook: None,
                ntfy_url: Some("https://ntfy.sh/example".into()),
            },
            trade: crate::trade::TradeSettings {
                league: Some("Standard".into()),
            },
            account: crate::account::AccountSettings {
                client_id: "myapp".into(),
                redirect_port: 8123,
                contact: "someone@example.com".into(),
            },
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
    }

    #[test]
    fn unknown_and_missing_fields_are_tolerated() {
        let path = temp_path("partial.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, r#"{"window":{"start_monitor":"X"},"future":1}"#).unwrap();
        let s = load(&path);
        assert_eq!(s.window.start_monitor.as_deref(), Some("X"));
        assert_eq!(s.window.last_rect, None);
        assert!(s.window.close_to_tray, "missing field takes the default");
    }
}
