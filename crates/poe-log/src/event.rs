use serde::Serialize;

/// Gameplay events recognised in `Client.txt`. Lines that match none of these are
/// kept as plain [`crate::LogLine`]s without an event.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LogEvent {
    /// `***** LOG FILE OPENING *****`: the game client started.
    SessionStart,
    /// `Generating level 15 area "G1_town" with seed 1`: an instance is being created.
    AreaGenerated {
        area_level: u32,
        area_id: String,
        seed: u64,
    },
    /// `[SCENE] Set Source [Clearfell]`: the player is now in this area.
    SceneEntered {
        name: String,
    },
    /// `[LOADING SCREEN] (Clearfell) Duration = 17.73 seconds`
    LoadingScreen {
        area: String,
        seconds: f32,
    },
    /// `: Name (Monk) is now level 12`
    LevelUp {
        character: String,
        class: String,
        level: u32,
    },
    /// `: Name has been slain.`
    Death {
        character: String,
    },
    /// `Successfully allocated passive skill id: attack_speed25, name: Attack Damage`.
    /// `id` is the node `id` field in the official skill tree export.
    PassiveAllocated {
        id: String,
        name: String,
    },
    /// `Successfully unallocated passive skill id: ..., name: ...`
    PassiveUnallocated {
        id: String,
        name: String,
    },
    /// `: You have received 2 Passive Skill Points.` (or Weapon Set Passive Skill Points)
    PassivePointsReceived {
        amount: u32,
        weapon_set: bool,
    },
    /// Chat message, including whispers.
    Chat {
        channel: ChatChannel,
        guild: Option<String>,
        sender: String,
        message: String,
    },
    /// `: Name has joined the area.`
    PlayerJoined {
        name: String,
    },
    /// `: Name has left the area.`
    PlayerLeft {
        name: String,
    },
    TradeAccepted,
    TradeCancelled,
    /// `: AFK mode is now ON. ...` / `... OFF.`
    Afk {
        on: bool,
    },
    /// `[WINDOW] Gained focus` / `[WINDOW] Lost focus`
    GameFocus {
        focused: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatChannel {
    Local,
    /// `#`
    Global,
    /// `$`
    Trade,
    /// `%`
    Party,
    /// `&`
    Guild,
    /// `@From`
    WhisperFrom,
    /// `@To`
    WhisperTo,
}
