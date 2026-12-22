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
    /// Minimum item level; `None` = any.
    #[serde(default)]
    pub item_level: Option<u32>,
    /// Minimum quality; `None` = any.
    #[serde(default)]
    pub quality: Option<u32>,
}

/// Elemental resistances, life, mana and attributes summed over every line.
#[derive(Debug, Default)]
struct Totals {
    /// Fire, cold, lightning.
    res: [f64; 3],
    res_lines: usize,
    life: (f64, usize),
    mana: (f64, usize),
    /// Strength, dexterity, intelligence.
    attr: [(f64, usize); 3],
}

const ELEMENTS: [&str; 3] = ["fire", "cold", "lightning"];
const ATTRIBUTES: [&str; 3] = ["strength", "dexterity", "intelligence"];

/// Add a line to the totals; false when it adds to none.
fn add_to_totals(t: &mut Totals, template: &str, value: f64) -> bool {
    let l = template.to_lowercase();
    if let Some(rest) = l.strip_prefix("+#% to ") {
        let Some(what) = rest
            .strip_suffix(" resistances")
            .or_else(|| rest.strip_suffix(" resistance"))
        else {
            return false;
        };
        let hit: Vec<usize> = if what == "all elemental" {
            vec![0, 1, 2]
        } else {
            let parts: Vec<&str> = what.split(" and ").collect();
            let hit: Vec<usize> = parts
                .iter()
                .filter_map(|w| ELEMENTS.iter().position(|e| e == w))
                .collect();
            // chaos, or a mix with chaos, is not elemental
            if hit.len() != parts.len() {
                return false;
            }
            hit
        };
        for i in hit {
            t.res[i] += value;
        }
        t.res_lines += 1;
        return true;
    }
    if let Some(what) = l.strip_prefix("+# to ") {
        match what {
            "maximum life" => {
                t.life.0 += value;
                t.life.1 += 1;
                return true;
            }
            "maximum mana" => {
                t.mana.0 += value;
                t.mana.1 += 1;
                return true;
            }
            "all attributes" => {
                for a in &mut t.attr {
                    a.0 += value;
                    a.1 += 1;
                }
                return true;
            }
            _ => {
                let hit: Vec<usize> = what
                    .split(" and ")
                    .filter_map(|w| ATTRIBUTES.iter().position(|a| *a == w))
                    .collect();
                if !hit.is_empty() && hit.len() == what.split(" and ").count() {
                    for i in hit {
                        t.attr[i].0 += value;
                        t.attr[i].1 += 1;
                    }
                    return true;
                }
            }
        }
    }
    false
}

fn pseudo(id: &str, text: String, total: f64, enabled: bool) -> StatFilter {
    StatFilter {
        id: Some(format!("pseudo.{id}")),
        text,
        kind: ModKind::Pseudo,
        value: Some(total),
        min: Some(default_min(total)),
        max: None,
        enabled,
    }
}

/// Trade-site totals for stats that come from more than one line. A total that
/// sums several lines replaces them in the search: they are switched off.
fn add_pseudo_filters(filters: &mut Vec<StatFilter>, item: &Item, unique: bool) {
    let mut t = Totals::default();
    // index into `filters` of every line that went into a total, per total
    let mut res_lines = Vec::new();
    let mut life_lines = Vec::new();
    let mut i = 0;
    for m in &item.mods {
        for s in &m.stats {
            let value = s.values.first().copied().unwrap_or(0.0);
            let before = (t.res_lines, t.life.1);
            if add_to_totals(&mut t, &s.template, value) {
                if t.res_lines != before.0 {
                    res_lines.push(i);
                }
                if t.life.1 != before.1 {
                    life_lines.push(i);
                }
            }
            i += 1;
        }
    }

    let mut out = Vec::new();
    let mut replaced: Vec<usize> = Vec::new();
    let several = |n: usize| n >= 2 && !unique;
    if t.res_lines > 0 {
        let total: f64 = t.res.iter().sum();
        out.push(pseudo(
            "pseudo_total_elemental_resistance",
            format!("+{total}% total Elemental Resistance"),
            total,
            several(t.res_lines),
        ));
        if several(t.res_lines) {
            replaced.extend(&res_lines);
        }
    }
    if t.life.1 > 0 {
        out.push(pseudo(
            "pseudo_total_life",
            format!("+{} total maximum Life", t.life.0),
            t.life.0,
            several(t.life.1),
        ));
        if several(t.life.1) {
            replaced.extend(&life_lines);
        }
    }
    if t.mana.1 >= 2 {
        out.push(pseudo(
            "pseudo_total_mana",
            format!("+{} total maximum Mana", t.mana.0),
            t.mana.0,
            false,
        ));
    }
    for (k, name) in ["Strength", "Dexterity", "Intelligence"].iter().enumerate() {
        let (total, lines) = t.attr[k];
        if lines >= 2 {
            out.push(pseudo(
                &format!("pseudo_total_{}", name.to_lowercase()),
                format!("+{total} total to {name}"),
                total,
                false,
            ));
        }
    }
    for i in replaced {
        if let Some(f) = filters.get_mut(i) {
            f.enabled = false;
        }
    }
    filters.splice(0..0, out);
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

    add_pseudo_filters(&mut filters, item, unique);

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
        item_level: None,
        quality: None,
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
        let mut groups = serde_json::Map::new();
        if let Some(c) = self.corrupted {
            groups.insert(
                "misc_filters".into(),
                json!({ "filters": { "corrupted": { "option": c.to_string() } } }),
            );
        }
        let mut type_filters = serde_json::Map::new();
        if let Some(min) = self.item_level {
            type_filters.insert("ilvl".into(), json!({ "min": min }));
        }
        if let Some(min) = self.quality {
            type_filters.insert("quality".into(), json!({ "min": min }));
        }
        if !type_filters.is_empty() {
            groups.insert("type_filters".into(), json!({ "filters": type_filters }));
        }
        if !groups.is_empty() {
            query["filters"] = Value::Object(groups);
        }
        json!({ "query": query, "sort": { "price": "asc" } })
    }
}
