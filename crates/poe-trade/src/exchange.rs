//! Bulk exchange on the trade site (`/api/trade2/exchange`): currency and other
//! stackable items, priced in another currency.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
struct Groups {
    result: Vec<Group>,
}

#[derive(Debug, Deserialize)]
struct Group {
    entries: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    id: String,
    text: String,
}

/// Exchange ids from `/api/trade2/data/static`, e.g. `Divine Orb` -> `divine`.
#[derive(Debug, Default)]
pub struct StaticIndex {
    by_text: HashMap<String, String>,
    by_id: HashMap<String, String>,
}

impl StaticIndex {
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        let groups: Groups = serde_json::from_str(json)?;
        let mut index = Self::default();
        for e in groups.result.into_iter().flat_map(|g| g.entries) {
            index
                .by_text
                .entry(e.text.clone())
                .or_insert_with(|| e.id.clone());
            index.by_id.entry(e.id).or_insert(e.text);
        }
        Ok(index)
    }

    pub fn id_for(&self, name: &str) -> Option<&str> {
        self.by_text.get(name).map(String::as_str)
    }

    pub fn text_for(&self, id: &str) -> Option<&str> {
        self.by_id.get(id).map(String::as_str)
    }
}

/// Currency to price something in: exalted orbs, or divine orbs for exalted orbs.
pub fn default_have(want: &str) -> &'static str {
    if want == "exalted" {
        "divine"
    } else {
        "exalted"
    }
}

/// Body for `POST /api/trade2/exchange/poe2/{league}`.
pub fn exchange_body(want: &str, have: &str, online_only: bool) -> Value {
    json!({
        "query": {
            "status": { "option": if online_only { "online" } else { "any" } },
            "have": [have],
            "want": [want],
        },
        "sort": { "have": "asc" },
        "engine": "new",
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Offer {
    /// What the buyer pays.
    pub pay_currency: String,
    pub pay_amount: f64,
    /// What the buyer gets.
    pub get_currency: String,
    pub get_amount: f64,
    /// How many the seller has.
    pub stock: Option<u64>,
    pub indexed: Option<String>,
}

impl Offer {
    /// Price of one unit of what is bought.
    pub fn unit_price(&self) -> f64 {
        if self.get_amount > 0.0 {
            self.pay_amount / self.get_amount
        } else {
            f64::INFINITY
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExchangeResult {
    pub id: String,
    pub total: u64,
    /// Cheapest first, as sorted by the trade site.
    pub offers: Vec<Offer>,
}

pub(crate) fn parse_exchange(v: &Value) -> ExchangeResult {
    // `result` is an object keyed by listing id; accept an array too
    let listings: Vec<&Value> = match &v["result"] {
        Value::Object(m) => m.values().collect(),
        Value::Array(a) => a.iter().collect(),
        _ => Vec::new(),
    };
    let mut offers = Vec::new();
    for l in listings {
        let indexed = l["listing"]["indexed"].as_str().map(str::to_owned);
        for o in l["listing"]["offers"].as_array().into_iter().flatten() {
            let (pay, get) = (&o["exchange"], &o["item"]);
            let (Some(pay_amount), Some(get_amount)) =
                (pay["amount"].as_f64(), get["amount"].as_f64())
            else {
                continue;
            };
            offers.push(Offer {
                pay_currency: pay["currency"].as_str().unwrap_or_default().to_owned(),
                pay_amount,
                get_currency: get["currency"].as_str().unwrap_or_default().to_owned(),
                get_amount,
                stock: get["stock"].as_u64(),
                indexed: indexed.clone(),
            });
        }
    }
    // object order is not guaranteed: sort again by unit price
    offers.sort_by(|a, b| a.unit_price().total_cmp(&b.unit_price()));
    ExchangeResult {
        id: v["id"].as_str().unwrap_or_default().to_owned(),
        total: v["total"].as_u64().unwrap_or(0),
        offers,
    }
}

/// Typical unit price: the median of the cheapest `n` offers. The very cheapest
/// offers are often bait or mistakes, so the minimum alone is misleading.
pub fn typical_price(offers: &[Offer], n: usize) -> Option<f64> {
    let mut prices: Vec<f64> = offers
        .iter()
        .take(n)
        .map(Offer::unit_price)
        .filter(|p| p.is_finite())
        .collect();
    if prices.is_empty() {
        return None;
    }
    prices.sort_by(f64::total_cmp);
    let mid = prices.len() / 2;
    Some(if prices.len().is_multiple_of(2) {
        (prices[mid - 1] + prices[mid]) / 2.0
    } else {
        prices[mid]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(pay: f64, get: f64) -> Offer {
        Offer {
            pay_currency: "exalted".into(),
            pay_amount: pay,
            get_currency: "divine".into(),
            get_amount: get,
            stock: None,
            indexed: None,
        }
    }

    #[test]
    fn static_ids_both_ways() {
        let idx = StaticIndex::from_json(
            r#"{"result":[{"id":"Currency","label":"Currency","entries":[
                {"id":"divine","text":"Divine Orb","image":"x"},
                {"id":"exalted","text":"Exalted Orb"}]}]}"#,
        )
        .unwrap();
        assert_eq!(idx.id_for("Divine Orb"), Some("divine"));
        assert_eq!(idx.text_for("exalted"), Some("Exalted Orb"));
        assert_eq!(idx.id_for("Nope"), None);
    }

    #[test]
    fn prices_exalted_in_divine() {
        assert_eq!(default_have("exalted"), "divine");
        assert_eq!(default_have("divine"), "exalted");
        let b = exchange_body("divine", "exalted", true);
        assert_eq!(b["query"]["want"][0], "divine");
        assert_eq!(b["query"]["have"][0], "exalted");
        assert_eq!(b["query"]["status"]["option"], "online");
    }

    #[test]
    fn reads_offers_from_an_object_result() {
        let v = json!({
            "id": "q", "total": 2,
            "result": {
                "b": { "listing": { "indexed": "t2", "offers": [
                    { "exchange": { "currency": "exalted", "amount": 540 },
                      "item": { "currency": "divine", "amount": 2, "stock": 100 } } ] } },
                "a": { "listing": { "indexed": "t1", "offers": [
                    { "exchange": { "currency": "exalted", "amount": 1 },
                      "item": { "currency": "divine", "amount": 1, "stock": 2 } } ] } }
            }
        });
        let r = parse_exchange(&v);
        assert_eq!(r.total, 2);
        assert_eq!(r.offers.len(), 2);
        assert_eq!(r.offers[0].unit_price(), 1.0);
        assert_eq!(r.offers[1].unit_price(), 270.0);
        assert_eq!(r.offers[1].stock, Some(100));
    }

    #[test]
    fn typical_price_ignores_a_bait_offer() {
        let offers = vec![
            offer(1.0, 1.0),
            offer(265.0, 1.0),
            offer(270.0, 1.0),
            offer(540.0, 2.0),
            offer(280.0, 1.0),
        ];
        assert_eq!(typical_price(&offers, 10), Some(270.0));
        assert_eq!(typical_price(&offers[..2], 10), Some(133.0));
        assert_eq!(typical_price(&[], 10), None);
    }
}
