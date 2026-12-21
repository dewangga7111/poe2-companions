//! Item text to [`Item`].
//!
//! The text is split into sections at `--------` lines. Each section is recognised by
//! its first line (`Requires:`, `Item Level:`, mod headers `{ ... }`) or by where it
//! sits: the `Name: value` block before `Item Level` holds properties, the first plain
//! block after it holds the explicit mods.

use std::fmt;

use crate::{
    item::{
        Damage, DamageType, Defences, Item, Mod, ModKind, Property, Rarity, Requirements, Weapon,
    },
    stat::Stat,
};

const SEPARATOR: &str = "--------";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// The text is not a copied item (no `Rarity:` line at the top).
    NotAnItem,
    /// `Rarity:` line but no name.
    MissingName,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnItem => write!(f, "not an item: no `Rarity:` line at the top"),
            Self::MissingName => write!(f, "item text has no name line"),
        }
    }
}

impl std::error::Error for ParseError {}

/// Quick check before parsing, e.g. for every clipboard change.
pub fn looks_like_item(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or("");
    first.starts_with("Rarity: ")
        || (first.starts_with("Item Class: ")
            && lines.next().is_some_and(|l| l.starts_with("Rarity: ")))
}

pub fn parse_item(text: &str) -> Result<Item, ParseError> {
    if !looks_like_item(text) {
        return Err(ParseError::NotAnItem);
    }
    let sections = split_sections(text);
    let (header, rest) = sections.split_first().ok_or(ParseError::NotAnItem)?;

    let mut class = String::new();
    let mut rarity = Rarity::Other;
    let mut names = Vec::new();
    for line in header {
        if let Some(v) = line.strip_prefix("Item Class: ") {
            class = v.to_owned();
        } else if let Some(v) = line.strip_prefix("Rarity: ") {
            rarity = Rarity::parse(v);
        } else {
            names.push(*line);
        }
    }
    let base = names.last().ok_or(ParseError::MissingName)?.to_string();
    let name = (names.len() > 1).then(|| names[0].to_owned());

    let mut item = Item {
        class,
        rarity,
        name,
        waystone_tier: number_after(&base, "(Tier "),
        gem_level: number_after(&base, "(Level "),
        base,
        item_level: None,
        quality: None,
        requirements: Requirements::default(),
        sockets: None,
        stack_size: None,
        weapon: None,
        defences: Defences::default(),
        properties: Vec::new(),
        granted_skills: Vec::new(),
        mods: Vec::new(),
        corrupted: false,
        unidentified: false,
        mirrored: false,
        fractured: false,
        advanced: false,
    };

    let mut after_item_level = false;
    let mut explicit_done = false;
    for section in rest {
        let first = section[0];
        if first.starts_with("Requires: ") || first == "Requirements:" {
            item.requirements = parse_requirements(section);
        } else if let Some(v) = first.strip_prefix("Item Level: ") {
            item.item_level = v.trim().parse().ok();
            after_item_level = true;
        } else if let Some(v) = first.strip_prefix("Sockets: ") {
            item.sockets = Some(v.trim().to_owned());
        } else if let Some(v) = first.strip_prefix("Stack Size: ") {
            item.stack_size = parse_stack(v);
        } else if section.len() == 1 && apply_flag(&mut item, first) {
            // flag line handled
        } else if first.starts_with("Grants Skill: ") {
            item.granted_skills.extend(
                section
                    .iter()
                    .filter_map(|l| l.strip_prefix("Grants Skill: "))
                    .map(str::to_owned),
            );
        } else if first.starts_with('{') {
            item.advanced = true;
            parse_advanced_mods(&mut item, section);
            explicit_done |= item.mods.iter().any(|m| {
                matches!(
                    m.kind,
                    ModKind::Prefix | ModKind::Suffix | ModKind::Unique | ModKind::Explicit
                )
            });
        } else if !after_item_level {
            parse_properties(&mut item, section);
        } else if item.rarity.has_mods() {
            let all_tagged = section.iter().all(|l| line_kind(l).is_some());
            if all_tagged || !explicit_done {
                let default = if item.rarity == Rarity::Unique {
                    ModKind::Unique
                } else {
                    ModKind::Explicit
                };
                for line in section {
                    item.mods
                        .push(simple_mod(line, line_kind(line).unwrap_or(default)));
                }
                explicit_done |= !all_tagged;
            }
            // later plain blocks are flavour text or usage notes
        }
    }
    Ok(item)
}

fn split_sections(text: &str) -> Vec<Vec<&str>> {
    let mut sections = vec![Vec::new()];
    for line in text.lines().map(str::trim) {
        if line == SEPARATOR {
            sections.push(Vec::new());
        } else if !line.is_empty() && !line.starts_with("Note: ") {
            sections.last_mut().unwrap().push(line);
        }
    }
    sections.retain(|s| !s.is_empty());
    sections
}

fn number_after(s: &str, marker: &str) -> Option<u32> {
    let rest = &s[s.find(marker)? + marker.len()..];
    rest.split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}

fn apply_flag(item: &mut Item, line: &str) -> bool {
    match line {
        "Corrupted" => item.corrupted = true,
        "Unidentified" => item.unidentified = true,
        "Mirrored" => item.mirrored = true,
        "Fractured Item" => item.fractured = true,
        _ => return false,
    }
    true
}

fn parse_stack(v: &str) -> Option<(u32, u32)> {
    let (a, b) = v.trim().split_once('/')?;
    let clean = |s: &str| s.replace(['.', ','], "").trim().parse().ok();
    Some((clean(a)?, clean(b)?))
}

/// Drop `(augmented)`, `(unmet)` and similar markers from a value.
fn strip_markers(v: &str) -> (String, bool) {
    let augmented = v.contains("(augmented)");
    let mut s = v.to_owned();
    for m in [" (augmented)", " (unmet)", "(augmented)", "(unmet)"] {
        s = s.replace(m, "");
    }
    (s.trim().to_owned(), augmented)
}

/// `Requires: Level 78, 89 Str, 163 (unmet) Dex` or the older multi-line form.
fn parse_requirements(section: &[&str]) -> Requirements {
    let mut req = Requirements::default();
    let mut set = |key: &str, value: Option<u32>| match key {
        "Level" => req.level = value,
        "Str" | "Strength" => req.str = value,
        "Dex" | "Dexterity" => req.dex = value,
        "Int" | "Intelligence" => req.int = value,
        _ => {}
    };
    if let Some(list) = section[0].strip_prefix("Requires: ") {
        for part in list.split(", ") {
            let (part, _) = strip_markers(part);
            if let Some(level) = part.strip_prefix("Level ") {
                set("Level", level.trim().parse().ok());
            } else if let Some((value, key)) = part.split_once(' ') {
                set(key.trim(), value.parse().ok());
            }
        }
    } else {
        for line in &section[1..] {
            if let Some((key, value)) = line.split_once(": ") {
                set(key.trim(), strip_markers(value).0.parse().ok());
            }
        }
    }
    req
}

fn parse_properties(item: &mut Item, section: &[&str]) {
    for line in section {
        let Some((key, raw)) = line.split_once(": ") else {
            continue;
        };
        let (value, augmented) = strip_markers(raw);
        let number = || leading_number(&value);
        match key {
            "Quality" => item.quality = number().map(|v| v as u32),
            "Level" => item.gem_level = number().map(|v| v as u32),
            "Armour" => item.defences.armour = number().map(|v| v as u32),
            "Evasion Rating" => item.defences.evasion = number().map(|v| v as u32),
            "Energy Shield" => item.defences.energy_shield = number().map(|v| v as u32),
            "Block chance" | "Chance to Block" => item.defences.block = number().map(|v| v as u32),
            "Critical Hit Chance" => weapon(item).crit = number(),
            "Attacks per Second" => weapon(item).attacks_per_second = number(),
            "Reload Time" => weapon(item).reload_time = number(),
            _ => {
                if let Some(kind) = key.strip_suffix(" Damage") {
                    let damage = parse_damage(kind, &value);
                    if !damage.is_empty() {
                        weapon(item).damage.extend(damage);
                    }
                }
            }
        }
        item.properties.push(Property {
            name: key.to_owned(),
            value,
            augmented,
        });
    }
}

fn weapon(item: &mut Item) -> &mut Weapon {
    item.weapon.get_or_insert_with(Weapon::default)
}

fn leading_number(s: &str) -> Option<f64> {
    let s = s.trim_start_matches('+');
    let end = s
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(s.len());
    s[..end].replace(',', "").parse().ok()
}

/// `74-231`, `10-273 (lightning)` or `27-36 (fire), 9-13 (cold)`.
fn parse_damage(kind: &str, value: &str) -> Vec<Damage> {
    let default = DamageType::from_tag(&kind.to_ascii_lowercase());
    value
        .split(", ")
        .filter_map(|part| {
            let (range, tag) = match part.split_once(" (") {
                Some((r, t)) => (r, DamageType::from_tag(t.trim_end_matches(')'))),
                None => (part, None),
            };
            let (min, max) = range.trim().split_once('-')?;
            Some(Damage {
                kind: tag.or(default)?,
                min: min.replace(',', "").parse().ok()?,
                max: max.replace(',', "").parse().ok()?,
            })
        })
        .collect()
}

const LINE_TAGS: [&str; 8] = [
    " (implicit)",
    " (enchant)",
    " (rune)",
    " (fractured)",
    " (crafted)",
    " (desecrated)",
    " (augmented)",
    " — Unscalable Value",
];

/// Remove trailing tags; report which were present.
fn strip_line_tags(line: &str) -> (&str, Vec<&'static str>) {
    let mut s = line;
    let mut found = Vec::new();
    'outer: loop {
        for tag in LINE_TAGS {
            if let Some(rest) = s.strip_suffix(tag) {
                s = rest;
                found.push(tag);
                continue 'outer;
            }
        }
        return (s, found);
    }
}

fn line_kind(line: &str) -> Option<ModKind> {
    let (_, tags) = strip_line_tags(line);
    tags.iter().find_map(|t| match *t {
        " (implicit)" => Some(ModKind::Implicit),
        " (enchant)" => Some(ModKind::Enchant),
        " (rune)" => Some(ModKind::Rune),
        _ => None,
    })
}

fn simple_mod(line: &str, kind: ModKind) -> Mod {
    let (text, tags) = strip_line_tags(line);
    Mod {
        kind,
        name: None,
        tier: None,
        tags: Vec::new(),
        fractured: tags.contains(&" (fractured)"),
        desecrated: tags.contains(&" (desecrated)"),
        crafted: tags.contains(&" (crafted)"),
        stats: vec![Stat::parse(text)],
    }
}

/// Ctrl+Alt+C: `{ Prefix Modifier "Vaporous" (Tier: 3) — Defences }` followed by
/// the mod's stat lines.
fn parse_advanced_mods(item: &mut Item, section: &[&str]) {
    let default = if item.rarity == Rarity::Unique {
        ModKind::Unique
    } else {
        ModKind::Explicit
    };
    let mut current: Option<Mod> = None;
    for line in section {
        if line.starts_with('{') {
            item.mods.extend(current.take());
            current = Some(parse_header(line, default));
            continue;
        }
        let m = current.get_or_insert_with(|| simple_mod("", line_kind(line).unwrap_or(default)));
        let (text, tags) = strip_line_tags(line);
        m.fractured |= tags.contains(&" (fractured)");
        m.stats.retain(|s| !s.text.is_empty());
        m.stats.push(Stat::parse(text));
    }
    item.mods.extend(current);
}

fn parse_header(line: &str, default: ModKind) -> Mod {
    let inner = line.trim_start_matches('{').trim_end_matches('}').trim();
    // some copies arrive with the em dash mangled to U+FFFD
    let (head, tags) = match inner
        .split_once(" — ")
        .or_else(|| inner.split_once(" \u{FFFD} "))
    {
        Some((h, t)) => (h, t.split(", ").map(|s| s.trim().to_owned()).collect()),
        None => (inner, Vec::new()),
    };
    let words = head.split(" Modifier").next().unwrap_or("");
    let has = |w: &str| words.split_whitespace().any(|x| x == w);
    let kind = if has("Implicit") {
        ModKind::Implicit
    } else if has("Prefix") {
        ModKind::Prefix
    } else if has("Suffix") {
        ModKind::Suffix
    } else if has("Unique") {
        ModKind::Unique
    } else {
        default
    };
    let name = head
        .split_once('"')
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(n, _)| n.to_owned());
    Mod {
        kind,
        name,
        tier: number_after(head, "(Tier: "),
        tags,
        fractured: has("Fractured"),
        desecrated: has("Desecrated"),
        crafted: has("Crafted"),
        stats: Vec::new(),
    }
}
