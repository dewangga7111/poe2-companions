//! Item -> trade search query, with filters the user can switch on and off.

use poe_item::{Item, ModKind, Rarity};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::data::{BaseIndex, StatGroup, StatIndex};

/// Default minimum: this share of the item's own value, so similar items show up.
const MIN_SHARE: f64 = 0.9;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatFilter {
    /// Trade stat id; `None` when the line could not be matched (shown, never sent).
    pub id: Option<String>,
    /// Line as on the item.
    pub text: String,
    /// Which part of the item it is from (`prefix`, `implicit`, ...).
    pub kind: ModKind,
    /// The item's value: the average when the line has two numbers (`Adds # to #`),
    /// as the trade site compares averages.
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemQuery {
    /// Base type (`type` on the trade site).
    pub base: Option<String>,
    /// Unique name.
    pub name: Option<String>,
    pub filters: Vec<StatFilter>,
    /// Only listings from sellers online now.
    pub online_only: bool,
    /// Only items with the same corrupted state; `None` = any.
    pub corrupted: Option<bool>,
}

fn group_for(kind: ModKind, fractured: bool) -> StatGroup {
    match kind {
        ModKind::Implicit => StatGroup::Implicit,
        ModKind::Enchant => StatGroup::Enchant,
        ModKind::Rune => StatGroup::Rune,
        _ if fractured => StatGroup::Fractured,
        _ => StatGroup::Explicit,
    }
}

/// Stats on weapons and armour that modify the item itself use `(Local)` ids.
fn is_local_item(item: &Item) -> bool {
    item.weapon.is_some()
        || item.defences.armour.is_some()
        || item.defences.evasion.is_some()
        || item.defences.energy_shield.is_some()
}

pub fn default_query(item: &Item, stats: &StatIndex, bases: &BaseIndex) -> ItemQuery {
    let local = is_local_item(item);
    let unique = item.rarity == Rarity::Unique;
    let mut filters = Vec::new();
    for m in &item.mods {
        for s in &m.stats {
            let matched = stats
                .find(group_for(m.kind, m.fractured), &s.template, local)
                // a fractured mod is also an explicit mod
                .or_else(|| {
                    stats
                        .find(StatGroup::Explicit, &s.template, local)
                        .filter(|_| m.fractured)
                });
            let sign = if matched.as_ref().is_some_and(|x| x.negated) {
                -1.0
            } else {
                1.0
            };
            let value = (!s.values.is_empty())
                .then(|| sign * s.values.iter().sum::<f64>() / s.values.len() as f64);
            // uniques are found by name; their rolls matter less than the name
            let enabled = matched.is_some()
                && !unique
                // implicits come with the base and narrow the search too much
                && matches!(m.kind, ModKind::Prefix | ModKind::Suffix | ModKind::Explicit);
            filters.push(StatFilter {
                id: matched.map(|x| x.id),
                text: s.text.clone(),
                kind: m.kind,
                min: value.map(default_min),
                max: None,
                value,
                enabled,
            });
        }
    }

    let base = match item.rarity {
        // unidentified rares and magic items carry affix words around the base
        _ if item.name.is_some() => Some(item.base.clone()),
        _ => bases
            .base_in(&item.base)
            .map(str::to_owned)
            .or(Some(item.base.clone())),
    };
    ItemQuery {
        base,
        name: item.name.clone().filter(|_| unique),
        filters,
        online_only: true,
        corrupted: item.corrupted.then_some(true),
    }
}

fn default_min(v: f64) -> f64 {
    let m = v * MIN_SHARE;
    // whole numbers for whole values, one decimal otherwise
    if v.fract() == 0.0 {
        m.floor()
    } else {
        (m * 10.0).floor() / 10.0
    }
}

impl ItemQuery {
    /// Body for `POST /api/trade2/search/poe2/{league}`.
    pub fn to_json(&self) -> Value {
        let filters: Vec<Value> = self
            .filters
            .iter()
            .filter(|f| f.enabled)
            .filter_map(|f| {
                let id = f.id.as_ref()?;
                let mut value = serde_json::Map::new();
                if let Some(min) = f.min {
                    value.insert("min".into(), json!(min));
                }
                if let Some(max) = f.max {
                    value.insert("max".into(), json!(max));
                }
                Some(json!({ "id": id, "value": value }))
            })
            .collect();

        let mut query = json!({
            "status": { "option": if self.online_only { "online" } else { "any" } },
            "stats": [{ "type": "and", "filters": filters }],
        });
        if let Some(base) = &self.base {
            query["type"] = json!(base);
        }
        if let Some(name) = &self.name {
            query["name"] = json!(name);
        }
        if let Some(c) = self.corrupted {
            query["filters"] = json!({
                "misc_filters": { "filters": { "corrupted": { "option": c.to_string() } } }
            });
        }
        json!({ "query": query, "sort": { "price": "asc" } })
    }
}
