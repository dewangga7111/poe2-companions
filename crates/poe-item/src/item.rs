//! Parsed item types.

use serde::{Deserialize, Serialize};

use crate::stat::Stat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Normal,
    Magic,
    Rare,
    Unique,
    Currency,
    Gem,
    Other,
}

impl Rarity {
    fn from_text(s: &str) -> Self {
        match s {
            "Normal" => Self::Normal,
            "Magic" => Self::Magic,
            "Rare" => Self::Rare,
            "Unique" => Self::Unique,
            "Currency" => Self::Currency,
            "Gem" => Self::Gem,
            _ => Self::Other,
        }
    }

    pub(crate) fn parse(s: &str) -> Self {
        Self::from_text(s.trim())
    }

    /// Items with affixes: their mod sections are read.
    pub fn has_mods(self) -> bool {
        matches!(self, Self::Normal | Self::Magic | Self::Rare | Self::Unique)
    }
}

/// Where a modifier comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModKind {
    Implicit,
    Enchant,
    Rune,
    Prefix,
    Suffix,
    Unique,
    /// Explicit mod from Ctrl+C text, where prefix or suffix is not shown.
    Explicit,
    /// A total the trade site computes over several lines (never parsed from item text).
    Pseudo,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mod {
    pub kind: ModKind,
    /// Affix name, e.g. `Vaporous` (Ctrl+Alt+C only).
    pub name: Option<String>,
    /// 1 is the best tier (Ctrl+Alt+C only).
    pub tier: Option<u32>,
    /// Tags such as `Elemental`, `Resistance` (Ctrl+Alt+C only).
    pub tags: Vec<String>,
    pub fractured: bool,
    pub desecrated: bool,
    pub crafted: bool,
    /// One stat for most mods, two or more for hybrid mods.
    pub stats: Vec<Stat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageType {
    Physical,
    Fire,
    Cold,
    Lightning,
    Chaos,
}

impl DamageType {
    pub(crate) fn from_tag(s: &str) -> Option<Self> {
        Some(match s {
            "physical" => Self::Physical,
            "fire" => Self::Fire,
            "cold" => Self::Cold,
            "lightning" => Self::Lightning,
            "chaos" => Self::Chaos,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Damage {
    pub kind: DamageType,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Weapon {
    pub damage: Vec<Damage>,
    /// Percent, e.g. 5.0.
    pub crit: Option<f64>,
    pub attacks_per_second: Option<f64>,
    pub reload_time: Option<f64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Dps {
    pub physical: f64,
    pub elemental: f64,
    pub chaos: f64,
    pub total: f64,
}

impl Weapon {
    /// Damage per second from the item's own numbers (quality and local mods are
    /// already in them).
    pub fn dps(&self) -> Option<Dps> {
        let aps = self.attacks_per_second?;
        let mut dps = Dps::default();
        for d in &self.damage {
            let v = (d.min + d.max) / 2.0 * aps;
            match d.kind {
                DamageType::Physical => dps.physical += v,
                DamageType::Chaos => dps.chaos += v,
                _ => dps.elemental += v,
            }
        }
        dps.total = dps.physical + dps.elemental + dps.chaos;
        Some(dps)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Defences {
    pub armour: Option<u32>,
    pub evasion: Option<u32>,
    pub energy_shield: Option<u32>,
    /// Percent.
    pub block: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Requirements {
    pub level: Option<u32>,
    pub str: Option<u32>,
    pub dex: Option<u32>,
    pub int: Option<u32>,
}

/// Any `Name: value` line from the property block, kept for display.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Property {
    pub name: String,
    pub value: String,
    /// Shown blue in game: changed by quality or mods.
    pub augmented: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    /// `Item Class:` line, e.g. `Two Hand Maces`.
    pub class: String,
    pub rarity: Rarity,
    /// Own name of rare and unique items.
    pub name: Option<String>,
    /// Base type line, e.g. `Prismatic Ring`. For magic items this still carries the
    /// affix words (`Crackling Temple Maul of the Brute`); for unidentified items it
    /// is the only name line.
    pub base: String,
    pub item_level: Option<u32>,
    /// Percent.
    pub quality: Option<u32>,
    pub requirements: Requirements,
    pub sockets: Option<String>,
    pub stack_size: Option<(u32, u32)>,
    /// Waystone tier from `Waystone (Tier 14)`.
    pub waystone_tier: Option<u32>,
    /// Gem level from the property block or the name line.
    pub gem_level: Option<u32>,
    pub weapon: Option<Weapon>,
    pub defences: Defences,
    pub properties: Vec<Property>,
    pub granted_skills: Vec<String>,
    pub mods: Vec<Mod>,
    pub corrupted: bool,
    pub unidentified: bool,
    pub mirrored: bool,
    pub fractured: bool,
    /// The text had Ctrl+Alt+C mod headers (tiers and affix names known).
    pub advanced: bool,
}

impl Item {
    pub fn mods_of(&self, kind: ModKind) -> impl Iterator<Item = &Mod> {
        self.mods.iter().filter(move |m| m.kind == kind)
    }

    pub fn dps(&self) -> Option<Dps> {
        self.weapon.as_ref().and_then(Weapon::dps)
    }
}
