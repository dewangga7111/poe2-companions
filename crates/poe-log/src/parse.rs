use chrono::NaiveDateTime;
use serde::Serialize;

use crate::event::{ChatChannel, LogEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Debug,
    Info,
    Warn,
    Error,
    Crit,
    Other,
}

/// One line of `Client.txt`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LogLine {
    /// Local time written by the game, second precision.
    pub timestamp: NaiveDateTime,
    /// `None` for lines without a `[LEVEL Client pid]` header, such as the session banner.
    pub severity: Option<Severity>,
    pub message: String,
    pub event: Option<LogEvent>,
}

const TIME_FORMAT: &str = "%Y/%m/%d %H:%M:%S";
const SESSION_BANNER: &str = "***** LOG FILE OPENING *****";

/// Parse one line. Returns `None` for blank or malformed lines.
///
/// Line layout:
/// `2026/12/14 11:02:10 44656343 f4ab5b1d [INFO Client 19492] message`
pub fn parse_line(line: &str) -> Option<LogLine> {
    let line = line.trim_end_matches(['\r', '\n']);
    let timestamp = NaiveDateTime::parse_from_str(line.get(..19)?, TIME_FORMAT).ok()?;
    let rest = line.get(19..)?.trim_start();

    if rest == SESSION_BANNER {
        return Some(LogLine {
            timestamp,
            severity: None,
            message: rest.to_owned(),
            event: Some(LogEvent::SessionStart),
        });
    }

    // skip the two numeric columns (uptime ms, source hash), then read "[LEVEL Client pid] "
    let open = rest.find('[')?;
    let close = open + rest[open..].find("] ")?;
    let header = &rest[open + 1..close];
    let severity = match header.split(' ').next()? {
        "DEBUG" => Severity::Debug,
        "INFO" => Severity::Info,
        "WARN" => Severity::Warn,
        "ERROR" => Severity::Error,
        "CRIT" => Severity::Crit,
        _ => Severity::Other,
    };
    let message = &rest[close + 2..];

    Some(LogLine {
        timestamp,
        severity: Some(severity),
        message: message.to_owned(),
        event: parse_message(severity, message),
    })
}

fn parse_message(severity: Severity, msg: &str) -> Option<LogEvent> {
    match severity {
        Severity::Debug => parse_area_generated(msg),
        Severity::Info => parse_info(msg),
        _ => None,
    }
}

/// `Generating level 15 area "G1_town" with seed 1`
fn parse_area_generated(msg: &str) -> Option<LogEvent> {
    let rest = msg.strip_prefix("Generating level ")?;
    let (level, rest) = rest.split_once(" area \"")?;
    let (area_id, rest) = rest.split_once("\" with seed ")?;
    Some(LogEvent::AreaGenerated {
        area_level: level.parse().ok()?,
        area_id: area_id.to_owned(),
        seed: rest.trim().parse().ok()?,
    })
}

fn parse_info(msg: &str) -> Option<LogEvent> {
    if let Some(system) = msg.strip_prefix(": ") {
        return parse_system(system);
    }
    if let Some(name) = msg
        .strip_prefix("[SCENE] Set Source [")
        .and_then(|s| s.strip_suffix(']'))
    {
        // the game also logs placeholder scenes while loading
        return match name {
            "(unknown)" | "(null)" | "" => None,
            _ => Some(LogEvent::SceneEntered {
                name: name.to_owned(),
            }),
        };
    }
    if let Some(rest) = msg.strip_prefix("[LOADING SCREEN] (") {
        let (area, rest) = rest.split_once(") Duration = ")?;
        let seconds = rest.strip_suffix(" seconds")?.parse().ok()?;
        return Some(LogEvent::LoadingScreen {
            area: area.to_owned(),
            seconds,
        });
    }
    if let Some(rest) = msg.strip_prefix("Successfully allocated passive skill id: ") {
        let (id, name) = split_passive(rest)?;
        return Some(LogEvent::PassiveAllocated { id, name });
    }
    if let Some(rest) = msg.strip_prefix("Successfully unallocated passive skill id: ") {
        let (id, name) = split_passive(rest)?;
        return Some(LogEvent::PassiveUnallocated { id, name });
    }
    match msg {
        "[WINDOW] Gained focus" => return Some(LogEvent::GameFocus { focused: true }),
        "[WINDOW] Lost focus" => return Some(LogEvent::GameFocus { focused: false }),
        _ => {}
    }
    parse_chat(msg)
}

/// `attack_speed25, name: Attack Damage`
fn split_passive(rest: &str) -> Option<(String, String)> {
    let (id, name) = rest.split_once(", name: ")?;
    Some((id.to_owned(), name.to_owned()))
}

/// Messages the game prints with an empty sender (`: text`).
fn parse_system(msg: &str) -> Option<LogEvent> {
    match msg {
        "Trade accepted." => return Some(LogEvent::TradeAccepted),
        "Trade cancelled." => return Some(LogEvent::TradeCancelled),
        _ => {}
    }
    if msg.starts_with("AFK mode is now ON") {
        return Some(LogEvent::Afk { on: true });
    }
    if msg.starts_with("AFK mode is now OFF") {
        return Some(LogEvent::Afk { on: false });
    }
    if let Some(rest) = msg.strip_prefix("You have received ") {
        let (amount, kind) = rest.split_once(' ')?;
        let weapon_set = match kind {
            "Passive Skill Points." | "Passive Skill Point." => false,
            "Weapon Set Passive Skill Points." | "Weapon Set Passive Skill Point." => true,
            _ => return None,
        };
        return Some(LogEvent::PassivePointsReceived {
            amount: amount.parse().ok()?,
            weapon_set,
        });
    }
    if let Some((who, level)) = msg.rsplit_once(" is now level ") {
        let (character, class) = who.rsplit_once(" (")?;
        return Some(LogEvent::LevelUp {
            character: character.to_owned(),
            class: class.strip_suffix(')')?.to_owned(),
            level: level.trim().parse().ok()?,
        });
    }
    if let Some(character) = msg.strip_suffix(" has been slain.") {
        return Some(LogEvent::Death {
            character: character.to_owned(),
        });
    }
    if let Some(name) = msg.strip_suffix(" has joined the area.") {
        return Some(LogEvent::PlayerJoined {
            name: name.to_owned(),
        });
    }
    if let Some(name) = msg.strip_suffix(" has left the area.") {
        return Some(LogEvent::PlayerLeft {
            name: name.to_owned(),
        });
    }
    None
}

/// `#<GUILD> Name: text`, `@From Name: text`, `Name: text` (local), ...
fn parse_chat(msg: &str) -> Option<LogEvent> {
    let (channel, rest) = if let Some(r) = msg.strip_prefix("@From ") {
        (ChatChannel::WhisperFrom, r)
    } else if let Some(r) = msg.strip_prefix("@To ") {
        (ChatChannel::WhisperTo, r)
    } else {
        match msg.chars().next()? {
            '#' => (ChatChannel::Global, &msg[1..]),
            '$' => (ChatChannel::Trade, &msg[1..]),
            '%' => (ChatChannel::Party, &msg[1..]),
            '&' => (ChatChannel::Guild, &msg[1..]),
            _ => (ChatChannel::Local, msg),
        }
    };

    let (guild, rest) = match rest.strip_prefix('<') {
        Some(r) => {
            let (tag, r) = r.split_once("> ")?;
            (Some(tag.to_owned()), r)
        }
        None => (None, rest),
    };

    let (sender, message) = rest.split_once(": ")?;
    // Character names have no spaces or brackets. This keeps engine lines such as
    // "Tile hash: 123" and "[STREAMLINE][XeSS]: Loaded" from being read as local chat.
    if sender.is_empty() || sender.contains(|c: char| c.is_whitespace() || c == '[' || c == ']') {
        return None;
    }
    Some(LogEvent::Chat {
        channel,
        guild,
        sender: sender.to_owned(),
        message: message.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(line: &str) -> Option<LogEvent> {
        parse_line(line).expect("line should parse").event
    }

    const P: &str = "2026/12/14 11:02:10 44656343 3ef23181 [INFO Client 19492] ";

    fn info(msg: &str) -> Option<LogEvent> {
        event(&format!("{P}{msg}"))
    }

    #[test]
    fn parses_header_fields() {
        let l = parse_line(
            "2026/12/14 11:02:10 44656343 f4ab5b1d [WARN Client 19492] Atlas input suspension DISABLED\r\n",
        )
        .unwrap();
        assert_eq!(l.timestamp.to_string(), "2026-12-14 11:02:10");
        assert_eq!(l.severity, Some(Severity::Warn));
        assert_eq!(l.message, "Atlas input suspension DISABLED");
        assert_eq!(l.event, None);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse_line(""), None);
        assert_eq!(parse_line("not a log line"), None);
        assert_eq!(parse_line("2026/12/14 11:02:10 no header here"), None);
    }

    #[test]
    fn session_banner() {
        assert_eq!(
            event("2026/12/14 10:43:33 ***** LOG FILE OPENING *****"),
            Some(LogEvent::SessionStart)
        );
    }

    #[test]
    fn area_generated() {
        assert_eq!(
            event(
                "2026/12/14 11:05:45 44871140 2caa05ff [DEBUG Client 19492] Generating level 15 area \"G1_town\" with seed 1"
            ),
            Some(LogEvent::AreaGenerated {
                area_level: 15,
                area_id: "G1_town".into(),
                seed: 1
            })
        );
    }

    #[test]
    fn scene_skips_placeholders() {
        assert_eq!(
            info("[SCENE] Set Source [Clearfell Encampment]"),
            Some(LogEvent::SceneEntered {
                name: "Clearfell Encampment".into()
            })
        );
        assert_eq!(info("[SCENE] Set Source [(unknown)]"), None);
        assert_eq!(info("[SCENE] Set Source [(null)]"), None);
    }

    #[test]
    fn loading_screen() {
        assert_eq!(
            info("[LOADING SCREEN] (The Riverbank) Duration = 17.7307 seconds"),
            Some(LogEvent::LoadingScreen {
                area: "The Riverbank".into(),
                seconds: 17.7307
            })
        );
    }

    #[test]
    fn passives() {
        assert_eq!(
            info("Successfully allocated passive skill id: attack_speed25, name: Attack Damage"),
            Some(LogEvent::PassiveAllocated {
                id: "attack_speed25".into(),
                name: "Attack Damage".into()
            })
        );
        assert_eq!(
            info(
                "Successfully unallocated passive skill id: projectiles21_, name: Projectile Damage"
            ),
            Some(LogEvent::PassiveUnallocated {
                id: "projectiles21_".into(),
                name: "Projectile Damage".into()
            })
        );
        assert_eq!(
            info(": You have received 2 Weapon Set Passive Skill Points."),
            Some(LogEvent::PassivePointsReceived {
                amount: 2,
                weapon_set: true
            })
        );
        assert_eq!(
            info(": You have received 1 Passive Skill Point."),
            Some(LogEvent::PassivePointsReceived {
                amount: 1,
                weapon_set: false
            })
        );
    }

    #[test]
    fn level_up_and_death() {
        assert_eq!(
            info(": Exile_Test (Duelist) is now level 12"),
            Some(LogEvent::LevelUp {
                character: "Exile_Test".into(),
                class: "Duelist".into(),
                level: 12
            })
        );
        assert_eq!(
            info(": Exile_Test has been slain."),
            Some(LogEvent::Death {
                character: "Exile_Test".into()
            })
        );
    }

    #[test]
    fn system_messages() {
        assert_eq!(info(": Trade accepted."), Some(LogEvent::TradeAccepted));
        assert_eq!(info(": Trade cancelled."), Some(LogEvent::TradeCancelled));
        assert_eq!(
            info(": AFK mode is now ON. Autoreply \"brb\""),
            Some(LogEvent::Afk { on: true })
        );
        assert_eq!(
            info(": AFK mode is now OFF."),
            Some(LogEvent::Afk { on: false })
        );
        assert_eq!(
            info(": Buyer_One has joined the area."),
            Some(LogEvent::PlayerJoined {
                name: "Buyer_One".into()
            })
        );
        assert_eq!(
            info(": Buyer_One has left the area."),
            Some(LogEvent::PlayerLeft {
                name: "Buyer_One".into()
            })
        );
        assert_eq!(info(": 3 Items identified"), None);
    }

    #[test]
    fn game_focus() {
        assert_eq!(
            info("[WINDOW] Lost focus"),
            Some(LogEvent::GameFocus { focused: false })
        );
    }

    fn chat(channel: ChatChannel, guild: Option<&str>, sender: &str, message: &str) -> LogEvent {
        LogEvent::Chat {
            channel,
            guild: guild.map(Into::into),
            sender: sender.into(),
            message: message.into(),
        }
    }

    #[test]
    fn chat_channels() {
        use ChatChannel::*;
        assert_eq!(
            info("#Sender_A: hello world"),
            Some(chat(Global, None, "Sender_A", "hello world"))
        );
        assert_eq!(
            info("$<GLD> Seller: WTS stuff: cheap"),
            Some(chat(Trade, Some("GLD"), "Seller", "WTS stuff: cheap"))
        );
        assert_eq!(info("%Friend: go"), Some(chat(Party, None, "Friend", "go")));
        assert_eq!(info("&Mate: hi"), Some(chat(Guild, None, "Mate", "hi")));
        assert_eq!(
            info("@From <TAG> Buyer_One: Hi, I would like to buy your Waystone"),
            Some(chat(
                WhisperFrom,
                Some("TAG"),
                "Buyer_One",
                "Hi, I would like to buy your Waystone"
            ))
        );
        assert_eq!(
            info("@To Buyer_One: sure, inviting"),
            Some(chat(WhisperTo, None, "Buyer_One", "sure, inviting"))
        );
        assert_eq!(
            info("Nearby_Guy: anyone?"),
            Some(chat(Local, None, "Nearby_Guy", "anyone?"))
        );
        // non-ASCII names occur in real logs
        assert_eq!(
            info("#Brushê: yo"),
            Some(chat(Global, None, "Brushê", "yo"))
        );
    }

    #[test]
    fn engine_lines_are_not_chat() {
        assert_eq!(info("Tile hash: 3301871651"), None);
        assert_eq!(info("Freeze actions: 1"), None);
        assert_eq!(info("[STARTUP] Game in 2.1 seconds"), None);
        assert_eq!(info("[STREAMLINE][XeSS]: Loaded version 2.1.0"), None);
    }

    #[test]
    fn warn_lines_never_produce_events() {
        assert_eq!(
            event(
                "2026/12/14 11:02:10 1 a [WARN Client 1] Successfully allocated passive skill id: x, name: y"
            ),
            None
        );
    }
}
