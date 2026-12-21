//! Blocking HTTP client for the trade site, rate limited per endpoint.

use std::{
    fmt,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::Value;

use crate::ratelimit::{Policy, parse_rules};

const BASE: &str = "https://www.pathofexile.com/api/trade2";
pub const SITE: &str = "https://www.pathofexile.com/trade2/search/poe2";
/// Ids per fetch request (trade site maximum).
pub const FETCH_MAX: usize = 10;
/// Waiting longer than this is reported instead of blocking the caller.
const MAX_WAIT: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum TradeError {
    /// Too many requests; try again after this many seconds.
    RateLimited(u64),
    Http(String),
    /// Error text from the trade site, e.g. an unknown league.
    Api(String),
}

impl fmt::Display for TradeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RateLimited(s) => write!(f, "rate limit trade site, coba lagi dalam {s} detik"),
            Self::Http(e) => write!(f, "gagal menghubungi trade site: {e}"),
            Self::Api(e) => write!(f, "trade site menolak: {e}"),
        }
    }
}

impl std::error::Error for TradeError {}

#[derive(Debug, Clone, Copy)]
enum Endpoint {
    Search,
    Fetch,
    Exchange,
    Data,
}

struct Limits {
    search: Policy,
    fetch: Policy,
    exchange: Policy,
    data: Policy,
}

impl Limits {
    fn get(&mut self, e: Endpoint) -> &mut Policy {
        match e {
            Endpoint::Search => &mut self.search,
            Endpoint::Fetch => &mut self.fetch,
            Endpoint::Exchange => &mut self.exchange,
            Endpoint::Data => &mut self.data,
        }
    }
}

pub struct TradeClient {
    agent: ureq::Agent,
    user_agent: String,
    limits: Mutex<Limits>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub id: String,
    pub total: u64,
    pub result: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Price {
    pub amount: f64,
    pub currency: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Listing {
    pub id: String,
    pub price: Option<Price>,
    /// ISO time the listing was indexed.
    pub indexed: Option<String>,
    pub account: Option<String>,
    pub online: bool,
    /// Ready-made whisper from the trade site.
    pub whisper: Option<String>,
    pub name: String,
    pub base: String,
    pub item_level: Option<u32>,
    pub corrupted: bool,
    /// Explicit mod lines, markup removed.
    pub mods: Vec<String>,
}

impl TradeClient {
    pub fn new(user_agent: impl Into<String>) -> Self {
        Self {
            agent: ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(15)))
                .http_status_as_error(false)
                .build()
                .into(),
            user_agent: user_agent.into(),
            // values seen from the trade site; replaced by its headers after the first call
            limits: Mutex::new(Limits {
                search: Policy::new(parse_rules("5:10:60,15:60:300,30:300:1800")),
                fetch: Policy::new(parse_rules("12:4:10,16:12:300")),
                exchange: Policy::new(parse_rules("5:15:60,10:90:300,30:300:1800")),
                data: Policy::new(parse_rules("5:10:60")),
            }),
        }
    }

    pub fn leagues(&self) -> Result<Value, TradeError> {
        self.call(Endpoint::Data, |a| {
            a.get(format!("{BASE}/data/leagues"))
                .header("User-Agent", &self.user_agent)
                .call()
        })
    }

    /// Raw `data/stats` JSON, for [`crate::StatIndex::from_json`].
    pub fn stats_json(&self) -> Result<String, TradeError> {
        self.call(Endpoint::Data, |a| {
            a.get(format!("{BASE}/data/stats"))
                .header("User-Agent", &self.user_agent)
                .call()
        })
        .map(|v| v.to_string())
    }

    /// Raw `data/items` JSON, for [`crate::BaseIndex::from_json`].
    pub fn items_json(&self) -> Result<String, TradeError> {
        self.call(Endpoint::Data, |a| {
            a.get(format!("{BASE}/data/items"))
                .header("User-Agent", &self.user_agent)
                .call()
        })
        .map(|v| v.to_string())
    }

    pub fn search(&self, league: &str, body: &Value) -> Result<SearchResult, TradeError> {
        let url = format!("{BASE}/search/poe2/{}", encode(league));
        let v = self.call(Endpoint::Search, |a| {
            a.post(&url)
                .header("User-Agent", &self.user_agent)
                .send_json(body)
        })?;
        Ok(SearchResult {
            id: v["id"].as_str().unwrap_or_default().to_owned(),
            total: v["total"].as_u64().unwrap_or(0),
            result: v["result"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    /// Raw `data/static` JSON (exchange ids), for [`crate::StaticIndex::from_json`].
    pub fn static_json(&self) -> Result<String, TradeError> {
        self.call(Endpoint::Data, |a| {
            a.get(format!("{BASE}/data/static"))
                .header("User-Agent", &self.user_agent)
                .call()
        })
        .map(|v| v.to_string())
    }

    /// Bulk exchange offers, body from [`crate::exchange_body`].
    pub fn exchange(
        &self,
        league: &str,
        body: &Value,
    ) -> Result<crate::ExchangeResult, TradeError> {
        let url = format!("{BASE}/exchange/poe2/{}", encode(league));
        let v = self.call(Endpoint::Exchange, |a| {
            a.post(&url)
                .header("User-Agent", &self.user_agent)
                .send_json(body)
        })?;
        Ok(crate::exchange::parse_exchange(&v))
    }

    /// Listings for up to [`FETCH_MAX`] ids of a search.
    pub fn fetch(&self, query_id: &str, ids: &[String]) -> Result<Vec<Listing>, TradeError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let ids = ids[..ids.len().min(FETCH_MAX)].join(",");
        let url = format!("{BASE}/fetch/{ids}?query={query_id}&realm=poe2");
        let v = self.call(Endpoint::Fetch, |a| {
            a.get(&url).header("User-Agent", &self.user_agent).call()
        })?;
        Ok(v["result"]
            .as_array()
            .map(|a| a.iter().filter_map(listing).collect())
            .unwrap_or_default())
    }

    fn call(
        &self,
        endpoint: Endpoint,
        send: impl FnOnce(&ureq::Agent) -> Result<ureq::http::Response<ureq::Body>, ureq::Error>,
    ) -> Result<Value, TradeError> {
        {
            let mut limits = self.limits.lock().unwrap();
            let policy = limits.get(endpoint);
            let wait = policy.wait(Instant::now());
            if wait > MAX_WAIT {
                return Err(TradeError::RateLimited(wait.as_secs() + 1));
            }
            // reserve the slot before sleeping so parallel calls queue behind it
            policy.record(Instant::now() + wait);
            drop(limits);
            thread::sleep(wait);
        }

        let mut res = send(&self.agent).map_err(|e| TradeError::Http(e.to_string()))?;
        let header = |name: &str| {
            res.headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
        };
        let rules = header("x-rate-limit-ip");
        let state = header("x-rate-limit-ip-state");
        let retry_after = header("retry-after").and_then(|s| s.parse::<u64>().ok());
        {
            let mut limits = self.limits.lock().unwrap();
            let policy = limits.get(endpoint);
            let now = Instant::now();
            policy.update(rules.as_deref(), state.as_deref(), now);
            if let Some(s) = retry_after {
                policy.block_for(Duration::from_secs(s), now);
            }
        }

        let status = res.status().as_u16();
        let body: Value = res.body_mut().read_json().unwrap_or(Value::Null);
        match status {
            200 => Ok(body),
            429 => Err(TradeError::RateLimited(retry_after.unwrap_or(60))),
            _ => Err(TradeError::Api(
                body["error"]["message"]
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("HTTP {status}")),
            )),
        }
    }
}

/// Percent-encode a path segment (league names have spaces).
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `[Resistances|Cold Resistance]` -> `Cold Resistance`, `[Lightning]` -> `Lightning`.
pub fn strip_markup(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']') else {
            break;
        };
        let inner = &rest[open + 1..open + close];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

fn listing(v: &Value) -> Option<Listing> {
    let l = &v["listing"];
    let item = &v["item"];
    let text = |v: &Value| v.as_str().map(str::to_owned);
    Some(Listing {
        id: text(&v["id"])?,
        price: l["price"]["amount"].as_f64().map(|amount| Price {
            amount,
            currency: text(&l["price"]["currency"]).unwrap_or_default(),
        }),
        indexed: text(&l["indexed"]),
        account: text(&l["account"]["name"]),
        online: !l["account"]["online"].is_null(),
        whisper: text(&l["whisper"]),
        name: text(&item["name"]).unwrap_or_default(),
        base: text(&item["typeLine"]).unwrap_or_default(),
        item_level: item["ilvl"].as_u64().map(|n| n as u32),
        corrupted: item["corrupted"].as_bool().unwrap_or(false),
        mods: item["explicitMods"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m.as_str().or_else(|| m["description"].as_str()))
                    .map(strip_markup)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_league_names() {
        assert_eq!(
            encode("Conquerors of Wraeclast"),
            "Conquerors%20of%20Wraeclast"
        );
    }

    #[test]
    fn strips_trade_markup() {
        assert_eq!(
            strip_markup("+18% to [Resistances|Cold Resistance]"),
            "+18% to Cold Resistance"
        );
        assert_eq!(
            strip_markup("Adds 1 to 6 [Lightning] damage to [Attack|Attacks]"),
            "Adds 1 to 6 Lightning damage to Attacks"
        );
        assert_eq!(strip_markup("no markup"), "no markup");
    }

    #[test]
    fn reads_a_fetch_result() {
        let v: Value = serde_json::json!({
            "id": "abc",
            "listing": {
                "indexed": "2026-12-21T07:41:36Z",
                "price": { "type": "~price", "amount": 1, "currency": "regal" },
                "account": { "name": "Seller#0001", "online": { "league": "X" } },
                "whisper": "@Someone Hi"
            },
            "item": {
                "name": "Bramble Grip", "typeLine": "Prismatic Ring", "ilvl": 72,
                "explicitMods": [{ "description": "+7 to [Intelligence|Intelligence]" }, "+14 to maximum Mana"]
            }
        });
        let l = listing(&v).unwrap();
        assert_eq!(
            l.price,
            Some(Price {
                amount: 1.0,
                currency: "regal".into()
            })
        );
        assert!(l.online);
        assert_eq!(l.item_level, Some(72));
        assert_eq!(l.mods, vec!["+7 to Intelligence", "+14 to maximum Mana"]);
    }
}
