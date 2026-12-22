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

#[test]
fn desecrated_mods_come_after_the_normal_pool() {
    use poe_craft::Source;
    let pool = data().pool("Ruby Ring").unwrap();
    let first = pool
        .iter()
        .position(|f| f.source == Source::Desecrated)
        .unwrap();
    assert!(pool[..first].iter().all(|f| f.source == Source::Normal));
    let desecrated: Vec<_> = pool[first..].iter().map(|f| f.group.as_str()).collect();
    assert_eq!(
        desecrated.len(),
        2,
        "map-only desecrated mods stay out: {desecrated:?}"
    );
    let cold = pool[first..]
        .iter()
        .find(|f| f.tiers[0].name == "of Kurgal")
        .unwrap();
    assert_eq!(cold.affix, Affix::Suffix);
    assert_eq!(cold.tiers[0].level, 65);
}

#[test]
fn gem_names_come_from_base_items() {
    let d = data();
    assert_eq!(
        d.gem_name("Metadata/Items/Gems/SupportGemMartialTempoTwo"),
        Some("Rapid Attacks II")
    );
    assert_eq!(
        d.gem_name("Metadata/Items/Gems/SkillGemChargedSlash"),
        Some("Charged Slash")
    );
    assert_eq!(d.gem_name("Metadata/Items/Rings/FourRing3"), None);
    // gems are not craftable bases
    assert!(d.base("Charged Slash").is_none());
}

#[test]
fn art_paths_for_gems_and_bases() {
    let d = data();
    assert_eq!(
        d.art("Metadata/Items/Gems/SkillGemChargedSlash"),
        Some("Art/2DItems/Gems/New/DuelistLightningAssaultGem.png")
    );
    assert_eq!(
        d.art("Ruby Ring"),
        Some("Art/2DItems/Rings/Basetypes/RubyRing.png")
    );
    assert_eq!(d.art("Metadata/Items/Gems/SupportGemMartialTempoTwo"), None);
}
