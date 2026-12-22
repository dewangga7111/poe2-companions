//! Affix pools for Path of Exile 2 base items.
//!
//! The data is the game's `Mods` and `BaseItemTypes` tables as exported by
//! RePoE (<https://repoe-fork.github.io/poe2/>). PoE2 game files carry only
//! 0/1 spawn weights, not the real ones, so every tier that can roll counts
//! the same here: probabilities built on this are estimates.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// Item classes that roll prefixes and suffixes.
const CRAFTABLE: &[&str] = &[
    "Amulet",
    "Belt",
    "Body Armour",
    "Boots",
    "Bow",
    "Buckler",
    "Claw",
    "CrestShield",
    "Crossbow",
    "Dagger",
    "Flail",
    "Focus",
    "Gloves",
    "Helmet",
    "One Hand Axe",
    "One Hand Mace",
    "One Hand Sword",
    "Quiver",
    "Ring",
    "Sceptre",
    "Spear",
    "Staff",
    "Talisman",
    "Targe",
    "TowerShield",
    "Two Hand Axe",
    "Two Hand Mace",
    "Two Hand Sword",
    "Wand",
    "Warstaff",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Affix {
    Prefix,
    Suffix,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Base {
    pub name: String,
    pub item_class: String,
    pub drop_level: u32,
    #[serde(skip)]
    tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Tier {
    /// 1 is the best tier that exists on this base.
    pub tier: u32,
    pub id: String,
    /// Affix name shown on the item, such as `Hale` or `of the Brute`.
    pub name: String,
    /// Lowest item level the tier rolls on.
    pub level: u32,
    pub text: String,
    pub weight: u32,
}

/// Where a modifier comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Regular prefixes and suffixes (orbs, drops).
    Normal,
    /// Desecrated modifiers, revealed with Abyssal bones.
    Desecrated,
}

/// Tiers of one mod group on one base, best first.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Family {
    pub source: Source,
    pub affix: Affix,
    pub group: String,
    pub tiers: Vec<Tier>,
}

#[derive(Debug, Clone)]
struct Mod {
    source: Source,
    id: String,
    name: String,
    affix: Affix,
    group: String,
    level: u32,
    text: String,
    spawn_weights: Vec<(String, u32)>,
}

pub struct CraftData {
    bases: Vec<Base>,
    mods: Vec<Mod>,
    /// Display names of skill and support gems by metadata path.
    gems: HashMap<String, String>,
    /// Inventory art (`Art/2DItems/....png`) by gem metadata path and by base name.
    art: HashMap<String, String>,
}

#[derive(Deserialize)]
struct RawMod {
    domain: String,
    generation_type: String,
    #[serde(default)]
    groups: Vec<String>,
    #[serde(default)]
    name: String,
    #[serde(default)]
    required_level: u32,
    #[serde(default)]
    spawn_weights: Vec<RawWeight>,
    #[serde(default)]
    text: Option<String>,
    #[serde(rename = "type", default)]
    kind: String,
}

#[derive(Deserialize)]
struct RawWeight {
    tag: String,
    weight: u32,
}

#[derive(Deserialize)]
struct RawVisual {
    dds_file: String,
}

#[derive(Deserialize)]
struct RawBase {
    #[serde(default)]
    visual_identity: Option<RawVisual>,
    domain: String,
    item_class: String,
    name: String,
    #[serde(default)]
    drop_level: u32,
    release_state: String,
    #[serde(default)]
    tags: Vec<String>,
}

/// `[Resistances|Cold Resistance]` shows as `Cold Resistance`, `[Fire]` as `Fire`.
pub fn plain_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']') else {
            out.push_str(&rest[open..]);
            return out;
        };
        let inner = &rest[open + 1..open + close];
        out.push_str(inner.rsplit('|').next().unwrap_or(inner));
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

impl CraftData {
    /// Parse RePoE `mods.json` and `base_items.json` (the `.min` files work too).
    pub fn from_repoe(mods_json: &str, bases_json: &str) -> Result<Self, serde_json::Error> {
        let raw_mods: BTreeMap<String, RawMod> = serde_json::from_str(mods_json)?;
        let raw_bases: BTreeMap<String, RawBase> = serde_json::from_str(bases_json)?;

        let mods = raw_mods
            .into_iter()
            .filter_map(|(id, m)| {
                let affix = match m.generation_type.as_str() {
                    "prefix" => Affix::Prefix,
                    "suffix" => Affix::Suffix,
                    _ => return None,
                };
                let source = match m.domain.as_str() {
                    "item" => Source::Normal,
                    "desecrated" => Source::Desecrated,
                    _ => return None,
                };
                Some(Mod {
                    source,
                    group: m.groups.into_iter().next().unwrap_or(m.kind),
                    id,
                    name: m.name,
                    affix,
                    level: m.required_level,
                    text: plain_text(m.text.as_deref().unwrap_or_default()),
                    spawn_weights: m
                        .spawn_weights
                        .into_iter()
                        .map(|w| (w.tag, w.weight))
                        .collect(),
                })
            })
            .collect();

        let gems = raw_bases
            .iter()
            .filter(|(_, b)| b.item_class.ends_with("Skill Gem") && !b.name.is_empty())
            .map(|(id, b)| (id.clone(), b.name.clone()))
            .collect();

        // gems by metadata path; bases by name, released ones first
        let png = |b: &RawBase| {
            b.visual_identity
                .as_ref()
                .and_then(|v| v.dds_file.strip_suffix(".dds"))
                .map(|p| format!("{p}.png"))
        };
        let mut art: HashMap<String, String> = HashMap::new();
        for (id, b) in &raw_bases {
            if let Some(p) = png(b)
                && b.item_class.ends_with("Skill Gem")
            {
                art.insert(id.clone(), p);
            }
        }
        for released in [true, false] {
            for b in raw_bases.values() {
                if (b.release_state == "released") != released
                    || b.item_class.ends_with("Skill Gem")
                {
                    continue;
                }
                if let Some(p) = png(b) {
                    art.entry(b.name.clone()).or_insert(p);
                }
            }
        }

        let mut seen = HashSet::new();
        let mut bases: Vec<Base> = raw_bases
            .into_values()
            .filter(|b| {
                b.domain == "item"
                    && b.release_state == "released"
                    && CRAFTABLE.contains(&b.item_class.as_str())
            })
            .filter(|b| seen.insert(b.name.clone()))
            .map(|b| Base {
                name: b.name,
                item_class: b.item_class,
                drop_level: b.drop_level,
                tags: b.tags,
            })
            .collect();
        bases.sort_by(|a, b| {
            (&a.item_class, a.drop_level, &a.name).cmp(&(&b.item_class, b.drop_level, &b.name))
        });
        Ok(Self {
            bases,
            mods,
            gems,
            art,
        })
    }

    /// Name of a gem by metadata path, such as `Rapid Attacks II` for
    /// `Metadata/Items/Gems/SupportGemMartialTempoTwo`.
    pub fn gem_name(&self, id: &str) -> Option<&str> {
        self.gems.get(id).map(String::as_str)
    }

    /// Inventory art path of a gem (by metadata path) or an item base (by name),
    /// relative to the RePoE site, such as `Art/2DItems/Rings/Basetypes/AmethystRing.png`.
    pub fn art(&self, key: &str) -> Option<&str> {
        self.art.get(key).map(String::as_str)
    }

    pub fn bases(&self) -> &[Base] {
        &self.bases
    }

    pub fn base(&self, name: &str) -> Option<&Base> {
        self.bases
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case(name))
    }

    /// Prefix and suffix families that can roll on a base: normal ones first, then
    /// desecrated; prefixes before suffixes in each.
    pub fn pool(&self, base_name: &str) -> Option<Vec<Family>> {
        let base = self.base(base_name)?;
        let tags: HashSet<&str> = base.tags.iter().map(String::as_str).collect();
        let mut families: BTreeMap<(Source, Affix, String), Vec<Tier>> = BTreeMap::new();
        for m in &self.mods {
            // the first listed tag the base has decides the weight
            let weight = m
                .spawn_weights
                .iter()
                .find(|(tag, _)| tags.contains(tag.as_str()))
                .map_or(0, |(_, w)| *w);
            if weight == 0 {
                continue;
            }
            families
                .entry((m.source, m.affix, m.group.clone()))
                .or_default()
                .push(Tier {
                    tier: 0,
                    id: m.id.clone(),
                    name: m.name.clone(),
                    level: m.level,
                    text: m.text.clone(),
                    weight,
                });
        }
        Some(
            families
                .into_iter()
                .map(|((source, affix, group), mut tiers)| {
                    tiers.sort_by(|a, b| b.level.cmp(&a.level).then_with(|| a.id.cmp(&b.id)));
                    for (i, t) in tiers.iter_mut().enumerate() {
                        t.tier = i as u32 + 1;
                    }
                    Family {
                        source,
                        affix,
                        group,
                        tiers,
                    }
                })
                .collect(),
        )
    }
}
