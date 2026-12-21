//! Price check an item text file against the live trade site.
//!
//! cargo run -p poe-trade --example price -- <league> <item.txt> <stats.json> <items.json>
//! (stats/items JSON from /api/trade2/data/stats and /data/items)

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [league, item, stats, items] = &args[..] else {
        eprintln!("usage: price <league> <item.txt> <stats.json> <items.json>");
        std::process::exit(2);
    };
    let read = |p: &str| std::fs::read_to_string(p).expect("read file");
    let item = poe_item::parse_item(&read(item)).expect("parse item");
    let stats = poe_trade::StatIndex::from_json(&read(stats)).expect("stats json");
    let bases = poe_trade::BaseIndex::from_json(&read(items)).expect("items json");

    let query = poe_trade::default_query(&item, &stats, &bases);
    for f in &query.filters {
        println!(
            "{} {:<45} {:?} min {:?}",
            if f.enabled { "[x]" } else { "[ ]" },
            f.text,
            f.id,
            f.min
        );
    }
    let client = poe_trade::TradeClient::new(concat!("poe2-companion/", env!("CARGO_PKG_VERSION")));
    let found = client.search(league, &query.to_json()).expect("search");
    println!("total {}", found.total);
    let listings = client.fetch(&found.id, &found.result).expect("fetch");
    for l in listings {
        let price = l
            .price
            .map(|p| format!("{} {}", p.amount, p.currency))
            .unwrap_or("-".into());
        println!(
            "{price:>14} | ilvl {:?} | {} {}",
            l.item_level, l.name, l.base
        );
    }
}
