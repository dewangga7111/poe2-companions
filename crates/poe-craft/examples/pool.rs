//! Print the affix pool of a base from RePoE files.
//!
//! cargo run -p poe-craft --example pool -- <mods.json> <base_items.json> "Ruby Ring"

use poe_craft::CraftData;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [mods, bases, base] = args.as_slice() else {
        eprintln!("usage: pool <mods.json> <base_items.json> <base name>");
        std::process::exit(2);
    };
    let started = std::time::Instant::now();
    let data = CraftData::from_repoe(
        &std::fs::read_to_string(mods).expect("read mods"),
        &std::fs::read_to_string(bases).expect("read bases"),
    )
    .expect("parse RePoE data");
    println!(
        "{} bases, parsed in {:?}",
        data.bases().len(),
        started.elapsed()
    );
    let Some(pool) = data.pool(base) else {
        eprintln!("unknown base {base}");
        std::process::exit(1);
    };
    for f in pool {
        let best = &f.tiers[0];
        println!(
            "{:?} {:<32} {:>2} tiers  T1 ilvl {:>2} {}",
            f.affix,
            f.group,
            f.tiers.len(),
            best.level,
            best.text.replace('\n', " / ")
        );
    }
}
