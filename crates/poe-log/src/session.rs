//! Running summary of what the log says: character, current area, deaths, acts,
//! passives and whispers.

use std::collections::VecDeque;

use chrono::NaiveDateTime;
use serde::Serialize;

use crate::{
    ChatChannel, LogEvent, LogLine,
    trade::{TradeRequest, parse_trade_whisper},
};

/// How many recent events [`Session::recent`] keeps.
pub const RECENT_LIMIT: usize = 100;
/// How many entries [`Session::death_log`] and [`Session::whispers`] keep.
pub const HISTORY_LIMIT: usize = 50;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Character {
    pub name: String,
    pub class: String,
    pub level: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Area {
    pub name: String,
    /// From the `Generating level N area ...` line before the scene change.
    pub level: Option<u32>,
    pub id: Option<String>,
    /// Campaign act, from area ids such as `G2_4`.
    pub act: Option<u32>,
    pub entered_at: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Passive {
    /// Node `id` in the official tree export, such as `attack_speed25`.
    pub id: String,
    pub name: String,
    pub at: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TimedEvent {
    pub at: NaiveDateTime,
    pub event: LogEvent,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeathRecord {
    pub at: NaiveDateTime,
    pub area: Option<String>,
    pub area_level: Option<u32>,
    pub character_level: Option<u32>,
}

/// Time spent in one campaign act. Only time inside the game counts: a stay ends at
/// the next area change or at the last log line before the client closed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActTime {
    pub act: u32,
    pub first_entered: NaiveDateTime,
    pub character_level_at_entry: Option<u32>,
    /// Closed stays only; add [`Session::active_stay`] for the live total.
    pub seconds: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActiveStay {
    pub act: u32,
    pub since: NaiveDateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Whisper {
    pub at: NaiveDateTime,
    pub incoming: bool,
    /// The other player.
    pub player: String,
    pub guild: Option<String>,
    pub message: String,
    /// Set when the text is a trade-site purchase request.
    pub trade: Option<TradeRequest>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Session {
    /// When the current game client session started.
    pub started_at: Option<NaiveDateTime>,
    /// Timestamp of the newest log line seen.
    pub last_seen: Option<NaiveDateTime>,
    pub character: Option<Character>,
    pub area: Option<Area>,
    /// Deaths in the current game client session.
    pub deaths: u32,
    /// Deaths across the whole log window, newest last.
    pub death_log: VecDeque<DeathRecord>,
    /// Campaign acts in order of act number.
    pub acts: Vec<ActTime>,
    pub active_stay: Option<ActiveStay>,
    /// Passives allocated according to the log, oldest first. The log only shows
    /// changes, so nodes taken before the log window are not listed.
    pub passives: Vec<Passive>,
    /// Whispers in and out, newest last.
    pub whispers: VecDeque<Whisper>,
    pub afk: bool,
    pub game_focused: Option<bool>,
    /// Interesting events, newest last. Public chat and loading noise are left out.
    pub recent: VecDeque<TimedEvent>,
    #[serde(skip)]
    pending_area: Option<(u32, String)>,
}

/// `G2_4` and `G2_town` are act 2. Other ids (maps, hideouts) have no act.
pub fn act_of(area_id: &str) -> Option<u32> {
    let rest = area_id.strip_prefix('G')?;
    let (num, _) = rest.split_once('_')?;
    num.parse().ok()
}

fn push_bounded<T>(list: &mut VecDeque<T>, item: T, limit: usize) {
    list.push_back(item);
    while list.len() > limit {
        list.pop_front();
    }
}

impl Session {
    /// Feed every parsed line, also those without an event: they keep
    /// [`Session::last_seen`] current, which bounds act time when the game closes.
    pub fn apply(&mut self, line: &LogLine) {
        let at = line.timestamp;
        let previous_seen = self.last_seen.replace(at);
        let Some(event) = &line.event else { return };
        let mut feed_worthy = is_feed_worthy(event);

        match event {
            LogEvent::SessionStart => {
                if let Some(end) = previous_seen {
                    self.close_stay(end);
                }
                self.started_at = Some(at);
                self.deaths = 0;
                self.afk = false;
                self.area = None;
                self.pending_area = None;
            }
            LogEvent::AreaGenerated {
                area_level,
                area_id,
                ..
            } => self.pending_area = Some((*area_level, area_id.clone())),
            LogEvent::SceneEntered { name } => feed_worthy = self.enter_area(name, at),
            LogEvent::LevelUp {
                character,
                class,
                level,
            } => {
                if self
                    .character
                    .as_ref()
                    .is_some_and(|c| &c.name != character)
                {
                    // switched character: passives and acts in the log belong to the old one
                    self.passives.clear();
                    self.acts.clear();
                    self.active_stay = None;
                }
                self.character = Some(Character {
                    name: character.clone(),
                    class: class.clone(),
                    level: *level,
                });
            }
            LogEvent::Death { character } => {
                if self.character.as_ref().is_none_or(|c| &c.name == character) {
                    self.deaths += 1;
                    let record = DeathRecord {
                        at,
                        area: self.area.as_ref().map(|a| a.name.clone()),
                        area_level: self.area.as_ref().and_then(|a| a.level),
                        character_level: self.character.as_ref().map(|c| c.level),
                    };
                    push_bounded(&mut self.death_log, record, HISTORY_LIMIT);
                }
            }
            LogEvent::PassiveAllocated { id, name } => self.passives.push(Passive {
                id: id.clone(),
                name: name.clone(),
                at,
            }),
            LogEvent::PassiveUnallocated { id, .. } => {
                if let Some(i) = self.passives.iter().rposition(|p| &p.id == id) {
                    self.passives.remove(i);
                }
            }
            LogEvent::Chat {
                channel: channel @ (ChatChannel::WhisperFrom | ChatChannel::WhisperTo),
                guild,
                sender,
                message,
            } => {
                let incoming = *channel == ChatChannel::WhisperFrom;
                let whisper = Whisper {
                    at,
                    incoming,
                    player: sender.clone(),
                    guild: guild.clone(),
                    message: message.clone(),
                    trade: if incoming {
                        parse_trade_whisper(message)
                    } else {
                        None
                    },
                };
                push_bounded(&mut self.whispers, whisper, HISTORY_LIMIT);
            }
            LogEvent::Afk { on } => self.afk = *on,
            LogEvent::GameFocus { focused } => self.game_focused = Some(*focused),
            _ => {}
        }

        if feed_worthy {
            let item = TimedEvent {
                at,
                event: event.clone(),
            };
            push_bounded(&mut self.recent, item, RECENT_LIMIT);
        }
    }

    /// Returns whether this counts as entering a new area.
    fn enter_area(&mut self, name: &str, at: NaiveDateTime) -> bool {
        let pending = self.pending_area.take();
        // The game repeats the scene line inside one area; only a new instance
        // (a fresh "Generating" line) or a new name counts as entering.
        if pending.is_none() && self.area.as_ref().is_some_and(|a| a.name == name) {
            return false;
        }
        let (level, id) = match pending {
            Some((level, id)) => (Some(level), Some(id)),
            None => (None, None),
        };
        let act = id.as_deref().and_then(act_of);

        // Scenes without a generated instance (such as the world map) don't change
        // which act the player is in; a generated non-campaign area ends the stay.
        if id.is_some() {
            self.close_stay(at);
            if let Some(act) = act {
                self.start_stay(act, at);
            }
        }

        self.area = Some(Area {
            name: name.to_owned(),
            level,
            id,
            act,
            entered_at: at,
        });
        true
    }

    fn start_stay(&mut self, act: u32, at: NaiveDateTime) {
        if !self.acts.iter().any(|a| a.act == act) {
            let entry = ActTime {
                act,
                first_entered: at,
                character_level_at_entry: self.character.as_ref().map(|c| c.level),
                seconds: 0,
            };
            let pos = self.acts.partition_point(|a| a.act < act);
            self.acts.insert(pos, entry);
        }
        self.active_stay = Some(ActiveStay { act, since: at });
    }

    fn close_stay(&mut self, end: NaiveDateTime) {
        let Some(stay) = self.active_stay.take() else {
            return;
        };
        let seconds = (end - stay.since).num_seconds().max(0);
        if let Some(entry) = self.acts.iter_mut().find(|a| a.act == stay.act) {
            entry.seconds += seconds;
        }
    }
}

fn is_feed_worthy(event: &LogEvent) -> bool {
    match event {
        LogEvent::Chat { channel, .. } => matches!(
            channel,
            ChatChannel::WhisperFrom | ChatChannel::WhisperTo | ChatChannel::Party
        ),
        LogEvent::AreaGenerated { .. }
        | LogEvent::LoadingScreen { .. }
        | LogEvent::GameFocus { .. } => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_line;

    fn feed(session: &mut Session, lines: &[&str]) {
        for (i, msg) in lines.iter().enumerate() {
            let line = if msg.starts_with("*****") {
                format!("2026/12/14 10:00:{i:02} {msg}")
            } else if let Some(debug) = msg.strip_prefix("DEBUG ") {
                format!("2026/12/14 10:00:{i:02} 1 a [DEBUG Client 1] {debug}")
            } else {
                format!("2026/12/14 10:00:{i:02} 1 a [INFO Client 1] {msg}")
            };
            session.apply(&parse_line(&line).unwrap());
        }
    }

    /// Lines with explicit times: `("10:05:00", "message")`.
    fn feed_at(session: &mut Session, lines: &[(&str, &str)]) {
        for (time, msg) in lines {
            let line = if msg.starts_with("*****") {
                format!("2026/12/14 {time} {msg}")
            } else if let Some(debug) = msg.strip_prefix("DEBUG ") {
                format!("2026/12/14 {time} 1 a [DEBUG Client 1] {debug}")
            } else {
                format!("2026/12/14 {time} 1 a [INFO Client 1] {msg}")
            };
            session.apply(&parse_line(&line).unwrap());
        }
    }

    #[test]
    fn act_of_reads_campaign_ids() {
        assert_eq!(act_of("G1_1"), Some(1));
        assert_eq!(act_of("G3_town"), Some(3));
        assert_eq!(act_of("Conquerors_ForestCamp"), None);
        assert_eq!(act_of("MapForest"), None);
    }

    #[test]
    fn act_time_counts_stays_and_stops_at_game_close() {
        let mut s = Session::default();
        feed_at(
            &mut s,
            &[
                ("10:00:00", ": Hero (Monk) is now level 1"),
                (
                    "10:00:00",
                    "DEBUG Generating level 1 area \"G1_1\" with seed 1",
                ),
                ("10:00:00", "[SCENE] Set Source [The Riverbank]"),
                // world map scene without a new instance: still act 1
                ("10:05:00", "[SCENE] Set Source [Act 1]"),
                (
                    "10:10:00",
                    "DEBUG Generating level 13 area \"G2_1\" with seed 2",
                ),
                ("10:10:00", "[SCENE] Set Source [Vastiri Outskirts]"),
                ("10:20:00", "Tile hash: 1"),
                // game closed at 10:20, reopened an hour later
                ("11:20:00", "***** LOG FILE OPENING *****"),
                (
                    "11:21:00",
                    "DEBUG Generating level 14 area \"G2_2\" with seed 3",
                ),
                ("11:21:00", "[SCENE] Set Source [Traitor's Passage]"),
                (
                    "11:31:00",
                    "DEBUG Generating level 1 area \"HideoutFelled\" with seed 4",
                ),
                ("11:31:00", "[SCENE] Set Source [Felled Hideout]"),
            ],
        );
        let secs: Vec<(u32, i64)> = s.acts.iter().map(|a| (a.act, a.seconds)).collect();
        assert_eq!(secs, [(1, 600), (2, 600 + 600)]);
        assert_eq!(s.acts[0].character_level_at_entry, Some(1));
        assert_eq!(s.active_stay, None, "hideout is not an act");
    }

    #[test]
    fn death_log_records_where_and_when() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                ": Hero (Monk) is now level 7",
                "DEBUG Generating level 8 area \"G1_4\" with seed 1",
                "[SCENE] Set Source [Grelwood]",
                ": Hero has been slain.",
            ],
        );
        assert_eq!(
            s.death_log.back().unwrap(),
            &DeathRecord {
                at: s.death_log.back().unwrap().at,
                area: Some("Grelwood".into()),
                area_level: Some(8),
                character_level: Some(7),
            }
        );
    }

    #[test]
    fn whispers_are_kept_with_trade_details() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "@From Buyer: Hi, I would like to buy your Gold Ring listed for 1 exalted in Standard (stash tab \"S\"; position: left 1, top 1)",
                "@To Buyer: sure",
                "#Spam: not a whisper",
            ],
        );
        assert_eq!(s.whispers.len(), 2);
        assert!(s.whispers[0].incoming);
        assert_eq!(s.whispers[0].trade.as_ref().unwrap().item, "Gold Ring");
        assert!(!s.whispers[1].incoming);
        assert_eq!(s.whispers[1].trade, None);
    }

    #[test]
    fn tracks_character_area_and_deaths() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "***** LOG FILE OPENING *****",
                "DEBUG Generating level 1 area \"G1_1\" with seed 42",
                "[SCENE] Set Source [(unknown)]",
                "[SCENE] Set Source [The Riverbank]",
                ": Hero (Monk) is now level 2",
                ": Hero has been slain.",
                ": Someone_Else has been slain.",
            ],
        );
        assert_eq!(
            s.character,
            Some(Character {
                name: "Hero".into(),
                class: "Monk".into(),
                level: 2
            })
        );
        let area = s.area.as_ref().unwrap();
        assert_eq!(area.name, "The Riverbank");
        assert_eq!(area.level, Some(1));
        assert_eq!(area.id.as_deref(), Some("G1_1"));
        assert_eq!(s.deaths, 1);
    }

    #[test]
    fn repeated_scene_line_keeps_entry_time() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "DEBUG Generating level 15 area \"G1_town\" with seed 1",
                "[SCENE] Set Source [Clearfell Encampment]",
                "[SCENE] Set Source [Clearfell Encampment]",
            ],
        );
        assert_eq!(
            s.area.unwrap().entered_at.to_string(),
            "2026-12-14 10:00:01"
        );
        assert_eq!(
            s.recent.len(),
            1,
            "a repeated scene line must not repeat in the feed"
        );
    }

    #[test]
    fn new_instance_of_same_area_counts_as_entering() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "DEBUG Generating level 2 area \"G1_2\" with seed 1",
                "[SCENE] Set Source [Clearfell]",
                "DEBUG Generating level 2 area \"G1_2\" with seed 2",
                "[SCENE] Set Source [Clearfell]",
            ],
        );
        assert_eq!(
            s.area.unwrap().entered_at.to_string(),
            "2026-12-14 10:00:03"
        );
    }

    #[test]
    fn passives_allocate_and_unallocate() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "Successfully allocated passive skill id: a1, name: A",
                "Successfully allocated passive skill id: b2, name: B",
                "Successfully unallocated passive skill id: a1, name: A",
            ],
        );
        let ids: Vec<_> = s.passives.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["b2"]);
    }

    #[test]
    fn switching_character_clears_passives() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                ": Main (Monk) is now level 30",
                "Successfully allocated passive skill id: a1, name: A",
                ": Alt (Witch) is now level 3",
            ],
        );
        assert!(s.passives.is_empty());
        assert_eq!(s.character.unwrap().name, "Alt");
    }

    #[test]
    fn new_game_session_resets_deaths_not_character() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                ": Hero (Monk) is now level 5",
                ": Hero has been slain.",
                "***** LOG FILE OPENING *****",
            ],
        );
        assert_eq!(s.deaths, 0);
        assert_eq!(s.character.unwrap().level, 5);
    }

    #[test]
    fn feed_keeps_whispers_but_not_public_chat() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "#Spammer: buy gold",
                "$Seller: WTS",
                "@From Buyer: hi, I'd like to buy",
                "[WINDOW] Lost focus",
            ],
        );
        assert_eq!(s.recent.len(), 1);
        assert!(matches!(
            s.recent[0].event,
            LogEvent::Chat {
                channel: ChatChannel::WhisperFrom,
                ..
            }
        ));
        assert_eq!(s.game_focused, Some(false));
    }

    #[test]
    fn feed_is_bounded() {
        let mut s = Session::default();
        let lines: Vec<String> = (0..RECENT_LIMIT + 10)
            .map(|i| format!(": P{i} has joined the area."))
            .collect();
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        // timestamps wrap past :59 in the helper, so feed in chunks of 50
        for chunk in refs.chunks(50) {
            feed(&mut s, chunk);
        }
        assert_eq!(s.recent.len(), RECENT_LIMIT);
    }
}
