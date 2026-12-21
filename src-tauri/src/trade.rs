//! Price check against the official trade site (crates/poe-trade).
//!
//! Stat and base-type data from the trade site is cached in the app cache dir and
//! refreshed once a day; a stale copy is used when the site cannot be reached.

use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use poe_trade::{BaseIndex, ItemQuery, Listing, Offer, StatIndex, StaticIndex, TradeClient};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::window::AppState;

const DATA_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TradeSettings {
    /// League to search in; `None` = the current challenge league.
    pub league: Option<String>,
}

pub struct TradeState {
    client: TradeClient,
    cache_dir: PathBuf,
    index: Mutex<Option<Arc<(StatIndex, BaseIndex)>>>,
    statics: Mutex<Option<Arc<StaticIndex>>>,
}

impl TradeState {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            client: TradeClient::new(concat!("poe2-companion/", env!("CARGO_PKG_VERSION"))),
            cache_dir,
            index: Mutex::new(None),
            statics: Mutex::new(None),
        }
    }

    /// Cached JSON when fresh, else download; fall back to a stale copy.
    fn data(
        &self,
        name: &str,
        download: impl Fn() -> Result<String, poe_trade::TradeError>,
    ) -> Result<String, String> {
        let path = self.cache_dir.join(name);
        let age = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok());
        if age.is_some_and(|a| a < DATA_MAX_AGE)
            && let Ok(text) = fs::read_to_string(&path)
        {
            return Ok(text);
        }
        match download() {
            Ok(text) => {
                let _ = fs::create_dir_all(&self.cache_dir);
                let _ = fs::write(&path, &text);
                Ok(text)
            }
            Err(e) => fs::read_to_string(&path).map_err(|_| e.to_string()),
        }
    }

    fn index(&self) -> Result<Arc<(StatIndex, BaseIndex)>, String> {
        if let Some(i) = self.index.lock().unwrap().clone() {
            return Ok(i);
        }
        let stats = self.data("trade-stats.json", || self.client.stats_json())?;
        let items = self.data("trade-items.json", || self.client.items_json())?;
        let index = Arc::new((
            StatIndex::from_json(&stats).map_err(|e| format!("data stat trade rusak: {e}"))?,
            BaseIndex::from_json(&items).map_err(|e| format!("data item trade rusak: {e}"))?,
        ));
        *self.index.lock().unwrap() = Some(index.clone());
        Ok(index)
    }
}

impl TradeState {
    fn statics(&self) -> Result<Arc<StaticIndex>, String> {
        if let Some(i) = self.statics.lock().unwrap().clone() {
            return Ok(i);
        }
        let json = self.data("trade-static.json", || self.client.static_json())?;
        let index = Arc::new(
            StaticIndex::from_json(&json).map_err(|e| format!("data exchange trade rusak: {e}"))?,
        );
        *self.statics.lock().unwrap() = Some(index.clone());
        Ok(index)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CurrencyResult {
    pub league: String,
    /// Exchange id and name of the copied item.
    pub want: String,
    pub want_text: String,
    /// What it is priced in.
    pub have: String,
    pub have_text: String,
    pub total: u64,
    /// Median of the cheapest offers, in `have` per one `want`.
    pub typical: Option<f64>,
    /// Size of the copied stack, to value the whole stack.
    pub stack: Option<u32>,
    pub offers: Vec<Offer>,
}

/// Offers looked at for the typical price.
const TYPICAL_OF: usize = 10;

/// Price a stackable item (currency, runes, essences ...) on the bulk exchange.
#[tauri::command]
pub async fn currency_price(
    app: AppHandle,
    league: String,
    text: String,
    have: Option<String>,
) -> Result<CurrencyResult, String> {
    blocking(move || {
        let item = poe_item::parse_item(&text).map_err(|e| e.to_string())?;
        let trade = app.state::<TradeState>();
        let statics = trade.statics()?;
        let want = statics
            .id_for(&item.base)
            .ok_or_else(|| format!("\"{}\" tidak ada di bulk exchange", item.base))?
            .to_owned();
        let have = have.unwrap_or_else(|| poe_trade::default_have(&want).to_owned());
        let found = trade
            .client
            .exchange(&league, &poe_trade::exchange_body(&want, &have, true))
            .map_err(|e| e.to_string())?;
        let mut offers = found.offers;
        offers.truncate(TYPICAL_OF);
        Ok(CurrencyResult {
            league,
            want_text: statics.text_for(&want).unwrap_or(&item.base).to_owned(),
            have_text: statics.text_for(&have).unwrap_or(&have).to_owned(),
            typical: poe_trade::typical_price(&offers, TYPICAL_OF),
            stack: item.stack_size.map(|(n, _)| n),
            total: found.total,
            want,
            have,
            offers,
        })
    })
    .await
}

/// Whether an item text is priced on the bulk exchange rather than by search.
#[tauri::command]
pub async fn is_exchange_item(app: AppHandle, text: String) -> Result<bool, String> {
    blocking(move || {
        let item = poe_item::parse_item(&text).map_err(|e| e.to_string())?;
        if item.stack_size.is_none() && !matches!(item.rarity, poe_item::Rarity::Currency) {
            return Ok(false);
        }
        Ok(app
            .state::<TradeState>()
            .statics()?
            .id_for(&item.base)
            .is_some())
    })
    .await
}

#[derive(Debug, Clone, Serialize)]
pub struct League {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceResult {
    pub total: u64,
    pub league: String,
    /// Same search on the trade site, for the browser.
    pub url: String,
    pub listings: Vec<Listing>,
}

pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// Challenge league first: it is where most players trade.
fn sort_leagues(mut leagues: Vec<League>) -> Vec<League> {
    let permanent = |id: &str| matches!(id, "Standard" | "Hardcore") || id.starts_with("HC ");
    leagues.sort_by_key(|l| (permanent(&l.id), l.id.starts_with("HC ")));
    leagues
}

#[tauri::command]
pub async fn trade_leagues(app: AppHandle) -> Result<Vec<League>, String> {
    blocking(move || {
        let v = app
            .state::<TradeState>()
            .client
            .leagues()
            .map_err(|e| e.to_string())?;
        let leagues = v["result"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|l| l["realm"].as_str().is_none_or(|r| r == "poe2"))
                    .filter_map(|l| {
                        Some(League {
                            id: l["id"].as_str()?.to_owned(),
                            text: l["text"].as_str().or(l["id"].as_str())?.to_owned(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(sort_leagues(leagues))
    })
    .await
}

#[tauri::command]
pub fn trade_settings(state: State<AppState>) -> TradeSettings {
    state.settings.lock().unwrap().trade.clone()
}

#[tauri::command]
pub fn set_trade_league(state: State<AppState>, league: Option<String>) {
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        s.trade.league = league;
        s.clone()
    };
    state.save(&snapshot);
}

/// Default search for an item text, with filters the page can change.
#[tauri::command]
pub async fn price_query(app: AppHandle, text: String) -> Result<ItemQuery, String> {
    blocking(move || {
        let item = poe_item::parse_item(&text).map_err(|e| e.to_string())?;
        let index = app.state::<TradeState>().index()?;
        Ok(poe_trade::default_query(&item, &index.0, &index.1))
    })
    .await
}

#[tauri::command]
pub async fn price_search(
    app: AppHandle,
    league: String,
    query: ItemQuery,
) -> Result<PriceResult, String> {
    blocking(move || {
        let trade = app.state::<TradeState>();
        let found = trade
            .client
            .search(&league, &query.to_json())
            .map_err(|e| e.to_string())?;
        let listings = trade
            .client
            .fetch(&found.id, &found.result)
            .map_err(|e| e.to_string())?;
        Ok(PriceResult {
            total: found.total,
            url: format!(
                "{}/{}/{}",
                poe_trade::SITE,
                league.replace(' ', "%20"),
                found.id
            ),
            league,
            listings,
        })
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_league_comes_first() {
        let l = |id: &str| League {
            id: id.into(),
            text: id.into(),
        };
        let sorted = sort_leagues(vec![l("Standard"), l("HC Dawn"), l("Hardcore"), l("Dawn")]);
        let ids: Vec<_> = sorted.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids[0], "Dawn");
        assert!(ids[1..].contains(&"Standard"));
    }
}
