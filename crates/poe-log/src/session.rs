//! Running summary of what the log says: character, current area, deaths, passives.

use std::collections::VecDeque;

use chrono::NaiveDateTime;
use serde::Serialize;

use crate::{ChatChannel, LogEvent, LogLine};

/// How many recent events [`Session::recent`] keeps.
pub const RECENT_LIMIT: usize = 100;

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

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Session {
    /// When the current game client session started.
    pub started_at: Option<NaiveDateTime>,
    pub character: Option<Character>,
    pub area: Option<Area>,
    /// Deaths in the current game client session.
    pub deaths: u32,
    /// Passives allocated according to the log, oldest first. The log only shows
    /// changes, so nodes taken before the log window are not listed.
    pub passives: Vec<Passive>,
    pub afk: bool,
    pub game_focused: Option<bool>,
    /// Interesting events, newest last. Public chat and loading noise are left out.
    pub recent: VecDeque<TimedEvent>,
    #[serde(skip)]
    pending_area: Option<(u32, String)>,
}

impl Session {
    pub fn apply(&mut self, line: &LogLine) {
        let Some(event) = &line.event else { return };
        let at = line.timestamp;
        let mut feed_worthy = is_feed_worthy(event);

        match event {
            LogEvent::SessionStart => {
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
                    // switched character: passives in the log belong to the old one
                    self.passives.clear();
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
            LogEvent::Afk { on } => self.afk = *on,
            LogEvent::GameFocus { focused } => self.game_focused = Some(*focused),
            _ => {}
        }

        if feed_worthy {
            self.recent.push_back(TimedEvent {
                at,
                event: event.clone(),
            });
            while self.recent.len() > RECENT_LIMIT {
                self.recent.pop_front();
            }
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
        self.area = Some(Area {
            name: name.to_owned(),
            level,
            id,
            entered_at: at,
        });
        true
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
