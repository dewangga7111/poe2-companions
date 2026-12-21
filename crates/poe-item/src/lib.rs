//! Parse Path of Exile 2 item text, as copied from the game with Ctrl+C (plain) or
//! Ctrl+Alt+C (with affix names, tiers and roll ranges). English client text only.

mod item;
mod parse;
mod stat;

pub use item::{
    Damage, DamageType, Defences, Dps, Item, Mod, ModKind, Property, Rarity, Requirements, Weapon,
};
pub use parse::{ParseError, looks_like_item, parse_item};
pub use stat::Stat;
