//! One modifier line: its numbers, their roll ranges, and a `#` template for matching.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Stat {
    /// Line as shown in game, without roll ranges or `(implicit)`-style tags.
    pub text: String,
    /// `text` with every number replaced by `#`, e.g. `+#% to Cold Resistance`.
    pub template: String,
    /// Rolled values, in order of appearance.
    pub values: Vec<f64>,
    /// Roll range per value, only present in Ctrl+Alt+C text. Same length as `values`.
    pub ranges: Vec<Option<(f64, f64)>>,
}

impl Stat {
    pub fn parse(line: &str) -> Self {
        let chars: Vec<char> = line.chars().collect();
        let mut text = String::new();
        let mut template = String::new();
        let mut values = Vec::new();
        let mut ranges = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            if let Some((value, end)) = number_at(&chars, i) {
                let raw: String = chars[i..end].iter().collect();
                let (range, after) = match range_at(&chars, end) {
                    Some((r, after)) => (Some(r), after),
                    None => (None, end),
                };
                text.push_str(&raw);
                template.push('#');
                values.push(value);
                ranges.push(range);
                i = after;
            } else {
                text.push(chars[i]);
                template.push(chars[i]);
                i += 1;
            }
        }
        Self {
            text,
            template,
            values,
            ranges,
        }
    }

    /// Where the roll sits in its range, 0.0 (worst) to 1.0 (best), averaged over all
    /// ranged values. `None` without ranges.
    pub fn roll_quality(&self) -> Option<f64> {
        let parts: Vec<f64> = self
            .values
            .iter()
            .zip(&self.ranges)
            .filter_map(|(v, r)| {
                let (lo, hi) = (*r)?;
                // ranges can be written high-low for "less" mods; normalise
                let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
                Some(if hi > lo {
                    ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
                } else {
                    1.0
                })
            })
            .collect();
        (!parts.is_empty()).then(|| parts.iter().sum::<f64>() / parts.len() as f64)
    }
}

/// A number starting at `i`: digits with an optional decimal part, and a minus sign
/// when it is not a hyphen inside a word or a range.
fn number_at(chars: &[char], i: usize) -> Option<(f64, usize)> {
    let prev = i.checked_sub(1).map(|p| chars[p]);
    if prev.is_some_and(|c| c.is_alphanumeric() || c == '.') {
        return None;
    }
    let mut j = i;
    if chars[j] == '-' {
        j += 1;
    }
    let digits_start = j;
    j = scan_digits(chars, j);
    if j == digits_start {
        return None;
    }
    if j + 1 < chars.len() && chars[j] == '.' && chars[j + 1].is_ascii_digit() {
        j += 1;
        while j < chars.len() && chars[j].is_ascii_digit() {
            j += 1;
        }
    }
    to_number(&chars[i..j]).map(|v| (v, j))
}

/// Digits from `j`, including `,` thousands groups as in `1,043`.
fn scan_digits(chars: &[char], mut j: usize) -> usize {
    let digit = |k: usize| chars.get(k).is_some_and(char::is_ascii_digit);
    while digit(j) {
        j += 1;
        if chars.get(j) == Some(&',') && (1..=3).all(|d| digit(j + d)) && !digit(j + 4) {
            j += 1;
        }
    }
    j
}

fn to_number(chars: &[char]) -> Option<f64> {
    chars
        .iter()
        .filter(|c| **c != ',')
        .collect::<String>()
        .parse()
        .ok()
}

/// `(lo-hi)` right after a value, as in `+12(9-12) to Strength`.
fn range_at(chars: &[char], i: usize) -> Option<((f64, f64), usize)> {
    if chars.get(i) != Some(&'(') {
        return None;
    }
    let (lo, j) = plain_number(chars, i + 1)?;
    if chars.get(j) != Some(&'-') {
        return None;
    }
    let (hi, k) = plain_number(chars, j + 1)?;
    (chars.get(k) == Some(&')')).then_some(((lo, hi), k + 1))
}

fn plain_number(chars: &[char], i: usize) -> Option<(f64, usize)> {
    let mut j = i;
    if chars.get(j) == Some(&'-') {
        j += 1;
    }
    j = scan_digits(chars, j);
    if chars.get(j) == Some(&'.') {
        j = scan_digits(chars, j + 1);
    }
    to_number(&chars[i..j]).map(|v| (v, j))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_line() {
        let s = Stat::parse("+15% to Cold Resistance");
        assert_eq!(s.text, "+15% to Cold Resistance");
        assert_eq!(s.template, "+#% to Cold Resistance");
        assert_eq!(s.values, vec![15.0]);
        assert_eq!(s.ranges, vec![None]);
        assert_eq!(s.roll_quality(), None);
    }

    #[test]
    fn ranges_are_removed_from_text() {
        let s = Stat::parse("Adds 10(1-16) to 273(239-300) Lightning Damage");
        assert_eq!(s.text, "Adds 10 to 273 Lightning Damage");
        assert_eq!(s.template, "Adds # to # Lightning Damage");
        assert_eq!(s.values, vec![10.0, 273.0]);
        assert_eq!(s.ranges, vec![Some((1.0, 16.0)), Some((239.0, 300.0))]);
    }

    #[test]
    fn decimals_and_reversed_ranges() {
        let s = Stat::parse("Leeches 7.59(7-7.9)% of Physical Damage as Mana");
        assert_eq!(s.text, "Leeches 7.59% of Physical Damage as Mana");
        assert_eq!(s.values, vec![7.59]);
        let q = s.roll_quality().unwrap();
        assert!((q - 0.6556).abs() < 0.001, "{q}");

        let s = Stat::parse("40(50-40)% less effect of Curses on Monsters");
        assert_eq!(s.ranges, vec![Some((50.0, 40.0))]);
        assert_eq!(s.roll_quality(), Some(0.0));
    }

    #[test]
    fn thousands_separators() {
        let s = Stat::parse("+1,250(1,000-1,500) to Armour");
        assert_eq!(s.text, "+1,250 to Armour");
        assert_eq!(s.template, "+# to Armour");
        assert_eq!(s.values, vec![1250.0]);
        assert_eq!(s.ranges, vec![Some((1000.0, 1500.0))]);
        // a list comma is not a thousands separator
        assert_eq!(Stat::parse("Gain 5,10 or 20").values, vec![5.0, 10.0, 20.0]);
    }

    #[test]
    fn negative_values_and_hyphenated_words() {
        let s = Stat::parse("-10% to Chaos Resistance");
        assert_eq!(s.values, vec![-10.0]);
        assert_eq!(s.template, "#% to Chaos Resistance");

        let s = Stat::parse("Gain 3 Life per Enemy Hit with Non-Critical Hits");
        assert_eq!(s.values, vec![3.0]);
        assert_eq!(
            s.template,
            "Gain # Life per Enemy Hit with Non-Critical Hits"
        );
    }
}
