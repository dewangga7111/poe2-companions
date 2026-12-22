use poe_item::{ModKind, parse_item};
use poe_trade::{BaseIndex, StatGroup, StatIndex, default_query};

fn data(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn item(name: &str) -> poe_item::Item {
    let path = format!(
        "{}/../poe-item/tests/items/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    parse_item(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn indexes() -> (StatIndex, BaseIndex) {
    (
        StatIndex::from_json(&data("stats.json")).unwrap(),
        BaseIndex::from_json(&data("items.json")).unwrap(),
    )
}

#[test]
fn matches_templates_without_plus_and_prefers_local_on_weapons() {
    let (stats, _) = indexes();
    let m = stats
        .find(StatGroup::Explicit, "+#% to Cold Resistance", false)
        .unwrap();
    assert_eq!(m.id, "explicit.stat_4220027924");
    assert!(!m.negated);

    let global = stats
        .find(StatGroup::Explicit, "+# to Accuracy Rating", false)
        .unwrap();
    let local = stats
        .find(StatGroup::Explicit, "+# to Accuracy Rating", true)
        .unwrap();
    assert_eq!(global.text, "# to Accuracy Rating");
    assert_eq!(local.text, "# to Accuracy Rating (Local)");

    assert!(
        stats
            .find(StatGroup::Explicit, "Nothing like this", false)
            .is_none()
    );
}

#[test]
fn reduced_matches_increased_with_negated_values() {
    let (stats, _) = indexes();
    let m = stats
        .find(StatGroup::Explicit, "#% reduced Movement Speed", false)
        .unwrap();
    assert_eq!(m.text, "#% increased Movement Speed");
    assert!(m.negated);
}

#[test]
fn finds_the_base_inside_a_magic_name() {
    let (_, bases) = indexes();
    assert_eq!(
        bases.base_in("Crackling Temple Maul of the Brute"),
        Some("Temple Maul")
    );
    assert_eq!(
        bases.base_in("Runeforged Temple Maul"),
        Some("Runeforged Temple Maul")
    );
    assert_eq!(bases.base_in("Prismatic Ring"), Some("Prismatic Ring"));
    assert_eq!(bases.base_in("Something Else"), None);
    assert!(bases.is_unique("The Eternal Spark"));
}

#[test]
fn default_query_for_a_rare_ring() {
    let (stats, bases) = indexes();
    let q = default_query(&item("rare_ring_advanced.txt"), &stats, &bases);
    assert_eq!(q.base.as_deref(), Some("Prismatic Ring"));
    assert_eq!(q.name, None);

    let cold = q
        .filters
        .iter()
        .find(|f| f.text == "+15% to Cold Resistance")
        .unwrap();
    assert_eq!(cold.id.as_deref(), Some("explicit.stat_4220027924"));
    assert_eq!(cold.value, Some(15.0));
    assert_eq!(cold.min, Some(13.0));
    // the implicit all-res and the cold suffix go into one total instead
    assert!(!cold.enabled);
    let res = &q.filters[0];
    assert_eq!(res.kind, ModKind::Pseudo);
    assert_eq!(
        res.id.as_deref(),
        Some("pseudo.pseudo_total_elemental_resistance")
    );
    assert_eq!(res.value, Some(8.0 * 3.0 + 15.0));
    assert_eq!(res.min, Some(35.0));
    assert!(res.enabled);
    assert_eq!(res.text, "+39% total Elemental Resistance");

    let implicit = q
        .filters
        .iter()
        .find(|f| f.kind == ModKind::Implicit)
        .unwrap();
    assert!(implicit.id.as_deref().unwrap().starts_with("implicit."));
    assert!(!implicit.enabled, "implicits are off by default");

    let body = q.to_json();
    assert_eq!(body["query"]["type"], "Prismatic Ring");
    assert_eq!(body["query"]["status"]["option"], "online");
    assert_eq!(body["sort"]["price"], "asc");
    assert!(
        body["query"].get("filters").is_none(),
        "no item level or quality by default"
    );
    let sent = body["query"]["stats"][0]["filters"].as_array().unwrap();
    assert_eq!(
        sent.len(),
        q.filters
            .iter()
            .filter(|f| f.enabled && f.id.is_some())
            .count()
    );
}

#[test]
fn weapon_uses_local_ids_and_averages_two_value_lines() {
    let (stats, bases) = indexes();
    let q = default_query(&item("crossbow_everything.txt"), &stats, &bases);
    let speed = q
        .filters
        .iter()
        .find(|f| f.text == "18% increased Attack Speed")
        .unwrap();
    assert_eq!(speed.id.as_deref(), Some("explicit.stat_210067635"));

    let adds = q
        .filters
        .iter()
        .find(|f| f.text.starts_with("Adds 10 to 273"))
        .unwrap();
    assert_eq!(adds.value, Some(141.5));
    assert!(
        adds.id.as_deref().unwrap().starts_with("fractured."),
        "{adds:?}"
    );

    // runes and enchants are shown but off by default
    let rune = q.filters.iter().find(|f| f.kind == ModKind::Rune).unwrap();
    assert!(!rune.enabled);
    assert_eq!(q.corrupted, Some(true));
    assert_eq!(
        q.to_json()["query"]["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
        "true"
    );
}

#[test]
fn unique_is_searched_by_name_with_stats_off() {
    let (stats, bases) = indexes();
    let q = default_query(&item("unique_focus.txt"), &stats, &bases);
    assert_eq!(q.name.as_deref(), Some("The Eternal Spark"));
    assert_eq!(q.base.as_deref(), Some("Crystal Focus"));
    assert!(q.filters.iter().all(|f| !f.enabled));
}

#[test]
fn magic_item_base_comes_from_the_name_line() {
    let (stats, bases) = indexes();
    let q = default_query(&item("magic_belt_implicit.txt"), &stats, &bases);
    assert_eq!(q.base.as_deref(), Some("Heavy Belt"));
}

#[test]
fn item_level_and_quality_go_in_type_filters() {
    let (stats, bases) = indexes();
    let mut q = default_query(&item("crossbow_everything.txt"), &stats, &bases);
    q.item_level = Some(80);
    q.quality = Some(20);
    let body = q.to_json();
    let f = &body["query"]["filters"];
    assert_eq!(f["type_filters"]["filters"]["ilvl"]["min"], 80);
    assert_eq!(f["type_filters"]["filters"]["quality"]["min"], 20);
    // corrupted stays next to them
    assert_eq!(f["misc_filters"]["filters"]["corrupted"]["option"], "true");
}

#[test]
fn single_resistance_offers_a_total_switched_off() {
    let (stats, bases) = indexes();
    let text = "Item Class: Boots\nRarity: Rare\nGale Stride\nLeather Shoes\n--------\nItem Level: 70\n--------\n+30% to Fire Resistance\n+20% to Chaos Resistance\n+50 to maximum Life\n+10 to maximum Life\n";
    let q = default_query(&poe_item::parse_item(text).unwrap(), &stats, &bases);
    let res = q
        .filters
        .iter()
        .find(|f| f.id.as_deref() == Some("pseudo.pseudo_total_elemental_resistance"))
        .unwrap();
    assert_eq!(res.value, Some(30.0), "chaos is not elemental");
    assert!(!res.enabled);
    let life = q
        .filters
        .iter()
        .find(|f| f.id.as_deref() == Some("pseudo.pseudo_total_life"))
        .unwrap();
    assert_eq!(life.value, Some(60.0));
    assert!(life.enabled, "two life lines");
    assert!(
        q.filters
            .iter()
            .filter(|f| f.text.ends_with("to maximum Life"))
            .all(|f| !f.enabled)
    );
}
