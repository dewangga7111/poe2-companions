//! Recognise the whisper text the trade site generates.
//!
//! Item listing:
//! `Hi, I would like to buy your Foo Bar listed for 5 exalted in Standard (stash tab "Sale"; position: left 3, top 7)`
//! Bulk / currency:
//! `Hi, I'd like to buy your 10 Exalted Orb for my 1 Divine Orb in Standard.`
//!
//! The exact text can change with patches; anything not matching is left as plain chat.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TradeRequest {
    pub item: String,
    pub price: Option<String>,
    pub league: Option<String>,
    pub stash: Option<String>,
    pub left: Option<u32>,
    pub top: Option<u32>,
    /// Anything the buyer wrote after the generated part.
    pub note: Option<String>,
}

const OPENINGS: [&str; 2] = ["Hi, I would like to buy your ", "Hi, I'd like to buy your "];
const PRICE_MARKERS: [&str; 2] = [" listed for ", " for my "];

pub fn parse_trade_whisper(message: &str) -> Option<TradeRequest> {
    let rest = OPENINGS.iter().find_map(|o| message.strip_prefix(o))?;

    let (item, rest) = match PRICE_MARKERS
        .iter()
        .filter_map(|m| rest.find(m).map(|i| (i, m.len())))
        .min()
    {
        Some((i, len)) => (&rest[..i], Some(&rest[i + len..])),
        None => (rest, None),
    };

    let mut req = TradeRequest {
        item: item.trim().to_owned(),
        price: None,
        league: None,
        stash: None,
        left: None,
        top: None,
        note: None,
    };

    let Some(rest) = rest else {
        // no price: "Hi, I would like to buy your X in League"
        if let Some((item, league)) = item.rsplit_once(" in ") {
            req.item = item.trim().to_owned();
            req.league = Some(clean_league(league));
        }
        return Some(req);
    };

    let (price, rest) = match rest.split_once(" in ") {
        Some((price, rest)) => (price, rest),
        None => (rest, ""),
    };
    req.price = Some(price.trim().to_owned()).filter(|p| !p.is_empty());

    let (league, tail) = match rest.find(" (") {
        Some(i) => (&rest[..i], &rest[i + 2..]),
        None => match rest.find(". ") {
            Some(i) => (&rest[..i], &rest[i + 2..]),
            None => (rest, ""),
        },
    };
    req.league = Some(clean_league(league)).filter(|l| !l.is_empty());

    let note = if let Some((inside, after)) = tail.split_once(')') {
        parse_stash(inside, &mut req);
        after
    } else {
        tail
    };
    req.note =
        Some(note.trim().trim_start_matches('.').trim().to_owned()).filter(|n| !n.is_empty());
    Some(req)
}

fn clean_league(s: &str) -> String {
    s.trim().trim_end_matches('.').to_owned()
}

/// `stash tab "Sale"; position: left 3, top 7`
fn parse_stash(inside: &str, req: &mut TradeRequest) {
    for part in inside.split(';') {
        let part = part.trim();
        if let Some(tab) = part.strip_prefix("stash tab ") {
            req.stash = Some(tab.trim_matches('"').to_owned());
        } else if let Some(pos) = part.strip_prefix("position: ") {
            for coord in pos.split(',') {
                let coord = coord.trim();
                if let Some(n) = coord.strip_prefix("left ") {
                    req.left = n.trim().parse().ok();
                } else if let Some(n) = coord.strip_prefix("top ") {
                    req.top = n.trim().parse().ok();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_listing_with_stash_position() {
        let r = parse_trade_whisper(
            "Hi, I would like to buy your Shavronne's Robe Silk Robe listed for 5 exalted in Standard (stash tab \"Sale 1\"; position: left 3, top 7)",
        )
        .unwrap();
        assert_eq!(r.item, "Shavronne's Robe Silk Robe");
        assert_eq!(r.price.as_deref(), Some("5 exalted"));
        assert_eq!(r.league.as_deref(), Some("Standard"));
        assert_eq!(r.stash.as_deref(), Some("Sale 1"));
        assert_eq!((r.left, r.top), (Some(3), Some(7)));
        assert_eq!(r.note, None);
    }

    #[test]
    fn league_with_spaces_and_buyer_note() {
        let r = parse_trade_whisper(
            "Hi, I would like to buy your Ring of Doom listed for 1 divine in Hardcore Some League (stash tab \"~b/o\"; position: left 1, top 2) can you do 0.8?",
        )
        .unwrap();
        assert_eq!(r.league.as_deref(), Some("Hardcore Some League"));
        assert_eq!(r.stash.as_deref(), Some("~b/o"));
        assert_eq!(r.note.as_deref(), Some("can you do 0.8?"));
    }

    #[test]
    fn bulk_currency() {
        let r = parse_trade_whisper(
            "Hi, I'd like to buy your 10 Exalted Orb for my 1 Divine Orb in Standard.",
        )
        .unwrap();
        assert_eq!(r.item, "10 Exalted Orb");
        assert_eq!(r.price.as_deref(), Some("1 Divine Orb"));
        assert_eq!(r.league.as_deref(), Some("Standard"));
        assert_eq!(r.stash, None);
    }

    #[test]
    fn no_price() {
        let r = parse_trade_whisper("Hi, I would like to buy your Gold Ring in Standard").unwrap();
        assert_eq!(r.item, "Gold Ring");
        assert_eq!(r.price, None);
        assert_eq!(r.league.as_deref(), Some("Standard"));
    }

    #[test]
    fn ordinary_whisper_is_not_trade() {
        assert_eq!(parse_trade_whisper("hi, still selling?"), None);
    }
}
