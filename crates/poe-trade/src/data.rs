//! Trade site reference data: stat ids (`/api/trade2/data/stats`) and base types
//! (`/api/trade2/data/items`), and matching item text against them.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
struct Groups<T> {
    result: Vec<Group<T>>,
}

#[derive(Debug, Deserialize)]
struct Group<T> {
    id: String,
    entries: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatEntry {
    /// e.g. `explicit.stat_4220027924`.
    pub id: String,
    /// e.g. `#% to Cold Resistance`.
    pub text: String,
}

/// Stat group on the trade site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StatGroup {
    Explicit,
    Implicit,
    Enchant,
    Rune,
    Fractured,
    Pseudo,
}

impl StatGroup {
    fn from_id(id: &str) -> Option<Self> {
        Some(match id {
            "explicit" => Self::Explicit,
            "implicit" => Self::Implicit,
            "enchant" => Self::Enchant,
            "rune" => Self::Rune,
            "fractured" => Self::Fractured,
            "pseudo" => Self::Pseudo,
            _ => return None,
        })
    }
}

/// A stat line matched to a trade stat id.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatMatch {
    pub id: String,
    pub text: String,
    /// The item says "reduced" / "less" where the trade stat says "increased" /
    /// "more": values must be negated.
    pub negated: bool,
}

#[derive(Debug, Default)]
pub struct StatIndex {
    by_text: HashMap<(StatGroup, String), StatEntry>,
}

impl StatIndex {
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        let groups: Groups<StatEntry> = serde_json::from_str(json)?;
        let mut by_text = HashMap::new();
        for g in groups.result {
            let Some(group) = StatGroup::from_id(&g.id) else {
                continue;
            };
            for e in g.entries {
                // multi-line stats use '\n'; item text puts each line separately,
                // so only single-line stats can be matched here
                by_text.entry((group, e.text.clone())).or_insert(e);
            }
        }
        Ok(Self { by_text })
    }

    pub fn len(&self) -> usize {
        self.by_text.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_text.is_empty()
    }

    /// Find the trade stat for a `#` template from poe-item. `local` prefers the
    /// `(Local)` variant, which weapons and armour use for their own stats.
    pub fn find(&self, group: StatGroup, template: &str, local: bool) -> Option<StatMatch> {
        let base = normalize(template);
        let mut tries = vec![(base.clone(), false)];
        // pad so the swap also works on the first or last word
        let padded = format!(" {base} ");
        for (from, to) in [(" reduced ", " increased "), (" less ", " more ")] {
            if padded.contains(from) {
                tries.push((padded.replace(from, to).trim().to_owned(), true));
            }
        }
        for (text, negated) in tries {
            let local_text = format!("{text} (Local)");
            let order = if local {
                [local_text.as_str(), text.as_str()]
            } else {
                [text.as_str(), local_text.as_str()]
            };
            for t in order {
                if let Some(e) = self.by_text.get(&(group, t.to_owned())) {
                    return Some(StatMatch {
                        id: e.id.clone(),
                        text: e.text.clone(),
                        negated,
                    });
                }
            }
        }
        None
    }
}

/// Trade texts drop the `+` sign in front of numbers (`+#% to X` -> `#% to X`) and
/// use single spaces.
fn normalize(template: &str) -> String {
    template
        .replace("+#", "#")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Deserialize)]
struct BaseEntry {
    #[serde(rename = "type")]
    base: String,
    #[serde(default)]
    name: Option<String>,
}

/// Known base types and unique names.
#[derive(Debug, Default)]
pub struct BaseIndex {
    /// Longest first, so `Runeforged Temple Maul` wins over `Temple Maul`.
    bases: Vec<String>,
    uniques: HashMap<String, Vec<String>>,
}

impl BaseIndex {
    pub fn from_json(json: &str) -> serde_json::Result<Self> {
        let groups: Groups<BaseEntry> = serde_json::from_str(json)?;
        let mut bases = Vec::new();
        let mut uniques: HashMap<String, Vec<String>> = HashMap::new();
        for e in groups.result.into_iter().flat_map(|g| g.entries) {
            match e.name {
                Some(name) => uniques.entry(name).or_default().push(e.base),
                None => bases.push(e.base),
            }
        }
        bases.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        bases.dedup();
        Ok(Self { bases, uniques })
    }

    /// Base type inside a name line, e.g. `Temple Maul` in
    /// `Crackling Temple Maul of the Brute`.
    pub fn base_in(&self, line: &str) -> Option<&str> {
        if let Some(b) = self.bases.iter().find(|b| *b == line) {
            return Some(b);
        }
        let padded = format!(" {line} ");
        self.bases
            .iter()
            .find(|b| padded.contains(&format!(" {b} ")))
            .map(String::as_str)
    }

    pub fn is_unique(&self, name: &str) -> bool {
        self.uniques.contains_key(name)
    }
}
