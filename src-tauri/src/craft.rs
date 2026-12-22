//! Crafting data: affix pools per base from RePoE, downloaded once a week and
//! kept in the app cache directory.

use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use poe_craft::{Base, CraftData, Family};
use tauri::State;

use crate::trade::blocking;

const SOURCE: &str = "https://repoe-fork.github.io/poe2/";
const MAX_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// `mods.min.json` is close to 10 MB; leave room for growth.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

pub struct CraftState {
    dir: PathBuf,
    data: Mutex<Option<Arc<CraftData>>>,
}

impl CraftState {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            dir: cache_dir.join("repoe"),
            data: Mutex::new(None),
        }
    }

    fn file(&self, name: &str) -> Result<String, String> {
        let path = self.dir.join(name);
        let age = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok());
        if age.is_some_and(|a| a < MAX_AGE)
            && let Ok(text) = fs::read_to_string(&path)
        {
            return Ok(text);
        }
        let download = || -> Result<String, String> {
            ureq::get(&format!("{SOURCE}{name}"))
                .header(
                    "User-Agent",
                    concat!("poe2-companion/", env!("CARGO_PKG_VERSION")),
                )
                .call()
                .map_err(|e| e.to_string())?
                .body_mut()
                .with_config()
                .limit(MAX_BYTES)
                .read_to_string()
                .map_err(|e| e.to_string())
        };
        match download() {
            Ok(text) => {
                let _ = fs::create_dir_all(&self.dir);
                let _ = fs::write(&path, &text);
                Ok(text)
            }
            // offline: an old copy is better than nothing
            Err(e) => fs::read_to_string(&path)
                .map_err(|_| format!("Gagal mengunduh data crafting ({name}): {e}")),
        }
    }

    fn data(&self) -> Result<Arc<CraftData>, String> {
        if let Some(d) = self.data.lock().unwrap().clone() {
            return Ok(d);
        }
        let mods = self.file("mods.min.json")?;
        let bases = self.file("base_items.min.json")?;
        let data = Arc::new(
            CraftData::from_repoe(&mods, &bases)
                .map_err(|e| format!("Data crafting rusak: {e}"))?,
        );
        *self.data.lock().unwrap() = Some(data.clone());
        Ok(data)
    }
}

/// Bases that roll affixes, grouped by item class.
#[tauri::command]
pub async fn craft_bases(state: State<'_, Arc<CraftState>>) -> Result<Vec<Base>, String> {
    let state = state.inner().clone();
    blocking(move || Ok(state.data()?.bases().to_vec())).await
}

#[tauri::command]
pub async fn craft_pool(
    state: State<'_, Arc<CraftState>>,
    base: String,
) -> Result<Vec<Family>, String> {
    let state = state.inner().clone();
    blocking(move || {
        state
            .data()?
            .pool(&base)
            .ok_or_else(|| format!("Base \"{base}\" tidak dikenal."))
    })
    .await
}

/// A gem as the build guide shows it.
#[derive(serde::Serialize)]
pub struct GemInfo {
    name: String,
    /// Full URL of the inventory art.
    icon: Option<String>,
}

/// Names and art of gems by metadata path; unknown ids are left out.
#[tauri::command]
pub async fn gem_info(
    state: State<'_, Arc<CraftState>>,
    ids: Vec<String>,
) -> Result<HashMap<String, GemInfo>, String> {
    let state = state.inner().clone();
    blocking(move || {
        let data = state.data()?;
        Ok(ids
            .into_iter()
            .filter_map(|id| {
                let name = data.gem_name(&id)?.to_owned();
                let icon = data.art(&id).map(|p| format!("{SOURCE}{p}"));
                Some((id, GemInfo { name, icon }))
            })
            .collect())
    })
    .await
}

/// Inventory art URLs of item bases by name; unknown names are left out.
#[tauri::command]
pub async fn base_icons(
    state: State<'_, Arc<CraftState>>,
    names: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    let state = state.inner().clone();
    blocking(move || {
        let data = state.data()?;
        Ok(names
            .into_iter()
            .filter_map(|n| {
                let url = format!("{SOURCE}{}", data.art(&n)?);
                Some((n, url))
            })
            .collect())
    })
    .await
}
