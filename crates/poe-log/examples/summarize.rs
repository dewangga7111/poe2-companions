//! Count recognised events in a real Client.txt, to check the parser against new patches.
//! Prints event counts only, never chat text or names.
//!
//!     cargo run -p poe-log --example summarize -- [path/to/Client.txt] [--shapes]
//!
//! `--shapes` also prints one sample per chat channel with every letter and digit masked,
//! to check what the parser matched without showing anyone's text.

use std::collections::BTreeMap;

use poe_log::{LogEvent, Tailer, locate, parse_line};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let shapes = args.iter().any(|a| a == "--shapes");
    let path = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(Into::into)
        .or_else(locate::find)
        .expect("Client.txt not found; pass its path as the first argument");
    println!("reading {}", path.display());

    let lines = Tailer::from_start(&path).poll().expect("read log");
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut samples: BTreeMap<String, String> = BTreeMap::new();
    let mut unparsed = 0;
    let mut session = poe_log::Session::default();
    for line in &lines {
        match parse_line(line) {
            None => unparsed += 1,
            Some(l) => {
                session.apply(&l);
                let key = match &l.event {
                    None => "(no event)".to_owned(),
                    Some(LogEvent::Chat { channel, .. }) => {
                        let key = format!("chat/{channel:?}");
                        samples
                            .entry(key.clone())
                            .or_insert_with(|| mask(&l.message));
                        key
                    }
                    Some(e) => serde_json_type(e),
                };
                *counts.entry(key).or_default() += 1;
            }
        }
    }
    println!("{} lines, {unparsed} not parseable", lines.len());
    for (k, v) in counts {
        println!("{v:>7}  {k}");
    }
    let runs: Vec<_> = session
        .maps
        .iter()
        .chain(session.current_map.as_ref())
        .collect();
    if !runs.is_empty() {
        println!("map runs:");
        for r in runs {
            println!(
                "  {} {} (lvl {}) {}s inside, {} entries, {} deaths",
                r.started_at, r.name, r.area_level, r.seconds, r.entries, r.deaths
            );
        }
    }
    if shapes {
        for (k, v) in samples {
            println!("{k}: {v}");
        }
    }
}

fn mask(text: &str) -> String {
    text.chars()
        .take(60)
        .map(|c| if c.is_alphanumeric() { 'x' } else { c })
        .collect()
}

fn serde_json_type(e: &LogEvent) -> String {
    format!("{e:?}")
        .split([' ', '{', '('])
        .next()
        .unwrap_or_default()
        .to_owned()
}
