//! Bulk exchange price on the live trade site.
//!
//! cargo run -p poe-trade --example exchange -- <league> <want id> [have id]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(league), Some(want)) = (args.first(), args.get(1)) else {
        eprintln!("usage: exchange <league> <want id> [have id]");
        std::process::exit(2);
    };
    let have = args
        .get(2)
        .map(String::as_str)
        .unwrap_or(poe_trade::default_have(want));
    let client = poe_trade::TradeClient::new(concat!("poe2-companion/", env!("CARGO_PKG_VERSION")));
    let r = client
        .exchange(league, &poe_trade::exchange_body(want, have, true))
        .expect("exchange");
    println!(
        "total {} | typical {:?} {have} per {want}",
        r.total,
        poe_trade::typical_price(&r.offers, 10)
    );
    for o in r.offers.iter().take(8) {
        println!(
            "{:>8} {} -> {} {} (stock {:?})",
            o.pay_amount, o.pay_currency, o.get_amount, o.get_currency, o.stock
        );
    }
}
