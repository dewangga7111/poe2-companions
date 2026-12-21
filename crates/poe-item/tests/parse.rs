use poe_item::{DamageType, ModKind, ParseError, Rarity, looks_like_item, parse_item};

fn fixture(name: &str) -> String {
    let path = format!("{}/tests/items/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn rejects_non_items() {
    assert!(!looks_like_item("hello there"));
    assert!(!looks_like_item(""));
    assert_eq!(
        parse_item("Item Class: Bows\nhello"),
        Err(ParseError::NotAnItem)
    );
    assert_eq!(
        parse_item("Rarity: Rare\n--------\n"),
        Err(ParseError::MissingName)
    );
}

#[test]
fn rare_weapon_plain_text() {
    let item = parse_item(&fixture("rare_bow.txt")).unwrap();
    assert_eq!(item.class, "Bows");
    assert_eq!(item.rarity, Rarity::Rare);
    assert_eq!(item.name.as_deref(), Some("Gale Thirst"));
    assert_eq!(item.base, "Rider Bow");
    assert_eq!(item.item_level, Some(80));
    assert_eq!(item.requirements.level, Some(51));
    assert_eq!(item.requirements.dex, Some(103));
    assert!(!item.advanced);

    let w = item.weapon.as_ref().unwrap();
    assert_eq!(w.damage.len(), 4);
    assert_eq!(w.damage[1].kind, DamageType::Fire);
    assert_eq!(w.crit, Some(5.0));
    let dps = item.dps().unwrap();
    assert!(close(dps.physical, 58.2), "{dps:?}");
    // (31.5 + 11 + 43.5) * 1.2
    assert!(close(dps.elemental, 103.2), "{dps:?}");
    assert!(close(dps.total, 161.4), "{dps:?}");

    assert_eq!(item.mods.len(), 5);
    assert!(item.mods.iter().all(|m| m.kind == ModKind::Explicit));
    assert_eq!(item.mods[3].stats[0].template, "+# to Accuracy Rating");
}

#[test]
fn advanced_text_gives_affixes_tiers_and_hybrids() {
    let item = parse_item(&fixture("rare_ring_advanced.txt")).unwrap();
    assert!(item.advanced);
    assert_eq!(item.weapon, None);

    let implicit: Vec<_> = item.mods_of(ModKind::Implicit).collect();
    assert_eq!(implicit.len(), 1);
    assert_eq!(
        implicit[0].stats[0].text,
        "+8% to all Elemental Resistances"
    );

    assert_eq!(item.mods_of(ModKind::Prefix).count(), 1);
    let suffixes: Vec<_> = item.mods_of(ModKind::Suffix).collect();
    assert_eq!(suffixes.len(), 3);
    let warmth = suffixes[1];
    assert_eq!(warmth.name.as_deref(), Some("of Warmth"));
    assert_eq!(warmth.tier, Some(3));
    assert_eq!(warmth.tags, vec!["Mana"]);
    // a second line without its own header belongs to the same mod
    assert_eq!(warmth.stats.len(), 2);
    assert_eq!(warmth.stats[1].text, "5% increased Light Radius");
    assert_eq!(suffixes[2].stats[0].roll_quality(), Some(1.0));
}

#[test]
fn every_section_type() {
    let item = parse_item(&fixture("crossbow_everything.txt")).unwrap();
    assert_eq!(item.quality, Some(20));
    assert_eq!(item.sockets.as_deref(), Some("S S"));
    assert_eq!(item.requirements.str, Some(89));
    assert_eq!(item.granted_skills, vec!["Level 18 Cackling Companions"]);
    assert!(item.corrupted && item.fractured);

    let w = item.weapon.as_ref().unwrap();
    assert_eq!(w.reload_time, Some(0.93));
    assert_eq!(w.damage[1].kind, DamageType::Lightning);

    assert_eq!(item.mods_of(ModKind::Enchant).count(), 1);
    assert_eq!(item.mods_of(ModKind::Rune).count(), 2);
    assert_eq!(item.mods_of(ModKind::Implicit).count(), 1);
    let prefixes: Vec<_> = item.mods_of(ModKind::Prefix).collect();
    assert_eq!(prefixes.len(), 3);
    assert!(prefixes[0].fractured);
    assert_eq!(prefixes[1].name.as_deref(), Some("Razor-sharp"));
    assert_eq!(prefixes[2].name.as_deref(), Some("Champion's"));
    assert_eq!(
        prefixes[2].stats.len(),
        2,
        "blank line inside the block must not split the mod"
    );
    let suffixes: Vec<_> = item.mods_of(ModKind::Suffix).collect();
    assert!(suffixes[0].desecrated);
    assert_eq!(suffixes[1].tier, Some(1));
}

#[test]
fn unique_flavour_text_is_not_a_mod() {
    let item = parse_item(&fixture("unique_focus.txt")).unwrap();
    assert_eq!(item.rarity, Rarity::Unique);
    assert_eq!(item.name.as_deref(), Some("The Eternal Spark"));
    assert_eq!(item.defences.energy_shield, Some(44));
    assert_eq!(item.mods.len(), 4);
    assert!(item.mods.iter().all(|m| m.kind == ModKind::Unique));
}

#[test]
fn magic_item_with_tagged_implicit_and_note() {
    let item = parse_item(&fixture("magic_belt_implicit.txt")).unwrap();
    assert_eq!(item.rarity, Rarity::Magic);
    assert_eq!(item.name, None);
    assert_eq!(item.base, "Hale Heavy Belt of the Lizard");
    let implicit: Vec<_> = item.mods_of(ModKind::Implicit).collect();
    assert_eq!(implicit[0].stats[0].text, "+11 to Strength");
    assert_eq!(item.mods_of(ModKind::Explicit).count(), 2);
    assert_eq!(item.mods[2].stats[0].values, vec![2.1]);
}

#[test]
fn waystone_tier_and_description() {
    let item = parse_item(&fixture("waystone.txt")).unwrap();
    assert_eq!(item.waystone_tier, Some(14));
    assert_eq!(item.properties.len(), 4);
    assert!(item.properties[1].augmented);
    assert_eq!(item.properties[1].value, "2");
    assert_eq!(item.mods.len(), 2, "usage text after the mods is not a mod");
    assert_eq!(
        item.mods[1].stats[0].text,
        "Players are periodically Cursed with Elemental Weakness"
    );
}

#[test]
fn currency_stack() {
    let item = parse_item(&fixture("currency.txt")).unwrap();
    assert_eq!(item.rarity, Rarity::Currency);
    assert_eq!(item.base, "Exalted Orb");
    assert_eq!(item.stack_size, Some((1234, 5000)));
    assert!(item.mods.is_empty());
}

#[test]
fn normal_item_with_windows_line_endings() {
    let item = parse_item(&fixture("normal_helmet_crlf.txt")).unwrap();
    assert_eq!(item.rarity, Rarity::Normal);
    assert_eq!(item.base, "Superior Divine Crown");
    assert_eq!(item.quality, Some(9));
    assert_eq!(item.defences.armour, Some(174));
    assert_eq!(item.requirements.int, Some(67));
    assert_eq!(item.item_level, Some(81));
}

#[test]
fn serializes_for_the_frontend() {
    let item = parse_item(&fixture("rare_ring_advanced.txt")).unwrap();
    let json = serde_json::to_value(&item).unwrap();
    assert_eq!(json["rarity"], "rare");
    assert_eq!(json["mods"][1]["kind"], "prefix");
}

#[test]
fn unidentified_rare_has_only_a_base_line() {
    let item = parse_item(&fixture("unidentified_wand.txt")).unwrap();
    assert!(item.unidentified);
    assert_eq!(item.name, None);
    assert_eq!(item.base, "Volatile Wand");
    assert_eq!(item.requirements.int, Some(113));
    assert_eq!(item.granted_skills, vec!["Level 15 Volatile Dead"]);
    assert!(item.mods.is_empty());
}

#[test]
fn thousands_separator_in_damage() {
    let item = parse_item(&fixture("crossbow_big_numbers.txt")).unwrap();
    let w = item.weapon.as_ref().unwrap();
    assert_eq!(w.damage[0].max, 1043.0);
    // (414 + 1043) / 2 * 2.07
    assert!(
        close(item.dps().unwrap().physical, 1508.0),
        "{:?}",
        item.dps()
    );
}
