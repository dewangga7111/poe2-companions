use poe_craft::{Affix, CraftData, plain_text};

fn data() -> CraftData {
    CraftData::from_repoe(
        include_str!("data/mods.json"),
        include_str!("data/base_items.json"),
    )
    .unwrap()
}

#[test]
fn only_released_craftable_bases_are_listed() {
    let d = data();
    let names: Vec<_> = d.bases().iter().map(|b| b.name.as_str()).collect();
    // Golden Hoop is unique only
    assert_eq!(names, ["Ruby Ring"]);
    assert_eq!(d.bases()[0].item_class, "Ring");
}

#[test]
fn ring_pool_has_families_with_best_tier_first() {
    let d = data();
    let pool = d.pool("ruby ring").unwrap();
    let life = pool
        .iter()
        .find(|f| f.group == "IncreasedLife")
        .expect("life on rings");
    assert_eq!(life.affix, Affix::Prefix);
    assert_eq!(life.tiers.len(), 8);
    assert_eq!(life.tiers[0].tier, 1);
    assert_eq!(life.tiers[0].name, "Virile");
    assert_eq!(life.tiers[0].level, 54);
    assert_eq!(life.tiers[7].name, "Hale");
    assert_eq!(life.tiers[7].text, "+(10-19) to maximum Life");

    let fire = pool.iter().find(|f| f.group == "FireResistance").unwrap();
    assert_eq!(fire.affix, Affix::Suffix);
    assert!(fire.tiers[0].text.contains("Fire Resistance"));
    assert!(!fire.tiers[0].text.contains('['));

    // prefixes sort before suffixes
    let first_suffix = pool.iter().position(|f| f.affix == Affix::Suffix).unwrap();
    assert!(
        pool[..first_suffix]
            .iter()
            .all(|f| f.affix == Affix::Prefix)
    );
}

#[test]
fn unknown_base_has_no_pool() {
    assert!(data().pool("Nonexistent Base").is_none());
}

#[test]
fn markup_is_removed() {
    assert_eq!(
        plain_text("+(5-8) to [Strength|Strength]"),
        "+(5-8) to Strength"
    );
    assert_eq!(
        plain_text("Adds 1 to 2 [Fire] damage"),
        "Adds 1 to 2 Fire damage"
    );
    assert_eq!(plain_text("broken [tag"), "broken [tag");
}
