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

/// One map: everything between first entering a map instance and leaving it for
/// another map, the campaign, or a closed client. Returning to the same instance
/// (same area id and seed) through a portal continues the run.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MapRun {
    pub area_id: String,
    pub name: String,
    pub area_level: u32,
    #[serde(skip)]
    seed: u64,
    pub started_at: NaiveDateTime,
    /// Last time the player left the map (or the start time while inside).
    pub last_exit: NaiveDateTime,
    /// Time inside the map, closed stays only; add the live stay from
    /// [`MapRun::inside_since`] while it is set.
    pub seconds: i64,
    /// Set while the player is inside the map.
    pub inside_since: Option<NaiveDateTime>,
    pub deaths: u32,
    /// Times entered, so `entries - 1` portals back in.
    pub entries: u32,
}

/// `MapSpiderWoods` and other `Map...` ids are endgame maps.
pub fn is_map(area_id: &str) -> bool {
    area_id.starts_with("Map")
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
    /// Finished map runs, newest last.
    pub maps: VecDeque<MapRun>,
    /// The map run in progress (inside the map, or out in hideout between portals).
    pub current_map: Option<MapRun>,
    #[serde(skip)]
    pending_area: Option<(u32, String, u64)>,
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
                    self.finish_map(end);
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
                seed,
            } => self.pending_area = Some((*area_level, area_id.clone(), *seed)),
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
                    if let Some(run) = self
                        .current_map
                        .as_mut()
                        .filter(|r| r.inside_since.is_some())
                    {
                        run.deaths += 1;
                    }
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
        let (level, id, seed) = match pending {
            Some((level, id, seed)) => (Some(level), Some(id), Some(seed)),
            None => (None, None, None),
        };
        let act = id.as_deref().and_then(act_of);

        // Scenes without a generated instance (such as the world map) don't change
        // which act the player is in; a generated non-campaign area ends the stay.
        if let Some(id) = &id {
            self.close_stay(at);
            if let Some(act) = act {
                self.start_stay(act, at);
            }
            self.track_map(
                id,
                name,
                level.unwrap_or(0),
                seed.unwrap_or(0),
                act.is_some(),
                at,
            );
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

    /// Map runs: a generated area is the same run when id and seed match.
    fn track_map(
        &mut self,
        id: &str,
        name: &str,
        level: u32,
        seed: u64,
        campaign: bool,
        at: NaiveDateTime,
    ) {
        // leaving the map (to hideout, town or anywhere): stop its clock
        if let Some(run) = self.current_map.as_mut()
            && let Some(since) = run.inside_since.take()
        {
            run.seconds += (at - since).num_seconds().max(0);
            run.last_exit = at;
        }
        if is_map(id) {
            if let Some(run) = self
                .current_map
                .as_mut()
                .filter(|r| r.area_id == id && r.seed == seed)
            {
                run.inside_since = Some(at);
                run.entries += 1;
                return;
            }
            self.finish_map(at);
            self.current_map = Some(MapRun {
                area_id: id.to_owned(),
                name: name.to_owned(),
                area_level: level,
                seed,
                started_at: at,
                last_exit: at,
                seconds: 0,
                inside_since: Some(at),
                deaths: 0,
                entries: 1,
            });
        } else if campaign {
            self.finish_map(at);
        }
    }

    /// Move the run in progress to [`Session::maps`].
    fn finish_map(&mut self, end: NaiveDateTime) {
        let Some(mut run) = self.current_map.take() else {
            return;
        };
        if let Some(since) = run.inside_since.take() {
            run.seconds += (end - since).num_seconds().max(0);
            run.last_exit = end;
        }
        push_bounded(&mut self.maps, run, HISTORY_LIMIT);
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

    /// Map run fixture: map, hideout, back to the same map, death, then a new map.
    fn map_lines() -> Vec<&'static str> {
        vec![
            ": Hero (Mercenary) is now level 70",
            "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 111",
            "[SCENE] Set Source [Spider Woods]",
            "DEBUG Generating level 65 area \"HideoutSummit\" with seed 1",
            "[SCENE] Set Source [Summit Hideout]",
            "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 111",
            "[SCENE] Set Source [Spider Woods]",
            ": Hero has been slain.",
            "DEBUG Generating level 66 area \"MapRiverside\" with seed 222",
            "[SCENE] Set Source [Riverside]",
        ]
    }

    #[test]
    fn map_runs_continue_through_portals() {
        let mut s = Session::default();
        feed(&mut s, &map_lines());
        assert_eq!(s.maps.len(), 1);
        let first = &s.maps[0];
        assert_eq!(first.area_id, "MapSpiderWoods");
        assert_eq!(first.name, "Spider Woods");
        assert_eq!(first.area_level, 65);
        assert_eq!(first.entries, 2);
        assert_eq!(first.deaths, 1);
        // inside from :02 to :04 and from :06 to :09; the hideout time is left out
        assert_eq!(first.seconds, 5);
        assert!(first.inside_since.is_none());

        let current = s.current_map.as_ref().unwrap();
        assert_eq!(current.area_id, "MapRiverside");
        assert_eq!(current.entries, 1);
        assert!(current.inside_since.is_some());
    }

    #[test]
    fn same_map_with_new_seed_is_a_new_run() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 1",
                "[SCENE] Set Source [Spider Woods]",
                "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 2",
                "[SCENE] Set Source [Spider Woods]",
            ],
        );
        assert_eq!(s.maps.len(), 1);
        assert_eq!(s.current_map.as_ref().unwrap().entries, 1);
    }

    #[test]
    fn campaign_area_or_closed_client_ends_the_run() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 1",
                "[SCENE] Set Source [Spider Woods]",
                "DEBUG Generating level 60 area \"G3_town\" with seed 1",
                "[SCENE] Set Source [Ziggurat Encampment]",
            ],
        );
        assert_eq!(s.maps.len(), 1);
        assert!(s.current_map.is_none());

        let mut s = Session::default();
        feed(
            &mut s,
            &[
                "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 1",
                "[SCENE] Set Source [Spider Woods]",
                "some line",
                "***** LOG FILE OPENING *****",
            ],
        );
        assert_eq!(s.maps.len(), 1);
        assert_eq!(
            s.maps[0].seconds, 1,
            "ends at the last line before the restart"
        );
    }

    #[test]
    fn deaths_in_hideout_do_not_count_for_the_map() {
        let mut s = Session::default();
        feed(
            &mut s,
            &[
                ": Hero (Mercenary) is now level 70",
                "DEBUG Generating level 65 area \"MapSpiderWoods\" with seed 1",
                "[SCENE] Set Source [Spider Woods]",
                "DEBUG Generating level 65 area \"HideoutSummit\" with seed 1",
                "[SCENE] Set Source [Summit Hideout]",
                ": Hero has been slain.",
            ],
        );
        assert_eq!(s.current_map.as_ref().unwrap().deaths, 0);
    }
}
