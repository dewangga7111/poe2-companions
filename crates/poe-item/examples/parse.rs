//! Parse item text files and print a short summary per item.
//!
//! cargo run -p poe-item --example parse -- [--json] <file>...
//! A file may hold several items separated by a line `=====`.
//! `--json` prints the full parsed item instead of a summary.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    for path in args.iter().filter(|a| *a != "--json") {
        let text = std::fs::read_to_string(path).expect("read file");
        for chunk in text.split("\n=====\n") {
            match poe_item::parse_item(chunk) {
                Ok(item) if json => {
                    println!("{}", serde_json::to_string(&item).unwrap());
                }
                Ok(item) => {
                    let mods: Vec<String> = item
                        .mods
                        .iter()
                        .map(|m| {
                            format!(
                                "{:?}{}x{}",
                                m.kind,
                                m.tier.map(|t| format!("T{t}")).unwrap_or_default(),
                                m.stats.len()
                            )
                        })
                        .collect();
                    println!(
                        "{:?} | {} | {} | ilvl {:?} | dps {:.1} | {}",
                        item.rarity,
                        item.name.as_deref().unwrap_or("-"),
                        item.base,
                        item.item_level,
                        item.dps().map(|d| d.total).unwrap_or(0.0),
                        mods.join(" ")
                    );
                }
                Err(e) => println!("ERROR {e}: {}", chunk.lines().next().unwrap_or("")),
            }
        }
    }
}
