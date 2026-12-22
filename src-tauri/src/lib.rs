mod account;
mod builds;
mod craft;
mod history;
mod hotkey;
mod item_watch;
mod log_watch;
mod notify;
mod placement;
mod pob_link;
mod settings;
mod trade;
mod tray;
mod window;

use serde::Serialize;
use tauri::Manager;

/// Basic facts about the running app, shown on the dashboard.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AppInfo {
    pub version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub debug: bool,
    /// Page to open at start, from env `POE2_COMPANION_PAGE`. Dev aid for screenshots.
    pub start_page: Option<String>,
}

impl AppInfo {
    pub fn current() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            debug: cfg!(debug_assertions),
            start_page: std::env::var("POE2_COMPANION_PAGE").ok(),
        }
    }
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo::current()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(hotkey::plugin())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let path = app.path().app_config_dir()?.join("settings.json");
            let settings = settings::load(&path);
            app.manage(window::AppState::new(settings, path));
            app.manage(log_watch::LogState::default());
            let db = app.path().app_data_dir()?.join("history.sqlite");
            app.manage(history::HistoryState(
                history::History::open(&db)
                    .inspect_err(|e| eprintln!("history db {}: {e}", db.display()))
                    .ok(),
            ));
            app.manage(hotkey::HotkeyState::default());
            app.manage(item_watch::ItemState::default());
            app.manage(trade::TradeState::new(app.path().app_cache_dir()?));
            app.manage(std::sync::Arc::new(craft::CraftState::new(
                app.path().app_cache_dir()?,
            )));
            app.manage(builds::BuildsState(
                app.path().app_data_dir()?.join("builds"),
            ));
            window::create_main(app.handle())?;
            tray::create(app.handle())?;
            log_watch::start(app.handle());
            hotkey::start(app.handle());
            item_watch::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            window::list_monitors,
            window::move_to_monitor,
            window::window_settings,
            window::set_start_monitor,
            window::set_close_to_tray,
            log_watch::log_status,
            log_watch::set_log_path,
            notify::notify_settings,
            notify::set_notify_settings,
            notify::notify_test,
            pob_link::fetch_pob_link,
            hotkey::hotkey_status,
            hotkey::set_hotkey,
            item_watch::item_status,
            item_watch::parse_item_text,
            trade::trade_leagues,
            trade::trade_settings,
            trade::set_trade_league,
            trade::price_query,
            trade::price_search,
            trade::currency_price,
            trade::is_exchange_item,
            history::history,
            history::passive_timelines,
            history::act_bests,
            history::set_map_loot,
            history::map_loot,
            history::character_snapshots,
            account::account_settings,
            account::set_account_settings,
            account::account_status,
            account::account_login,
            account::account_logout,
            account::account_characters,
            account::account_character,
            craft::craft_bases,
            craft::craft_pool,
            craft::gem_info,
            craft::base_icons,
            builds::builds_list,
            builds::build_import,
            builds::build_delete,
            builds::build_open_link,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_matches_package_version() {
        let info = AppInfo::current();
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
        assert!(!info.os.is_empty());
    }

    #[test]
    fn app_info_serializes_with_expected_keys() {
        let json = serde_json::to_value(AppInfo::current()).unwrap();
        for key in ["version", "os", "arch", "debug", "start_page"] {
            assert!(json.get(key).is_some(), "missing key {key}");
        }
    }
}
