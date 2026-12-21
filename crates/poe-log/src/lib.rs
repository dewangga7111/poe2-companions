//! Read Path of Exile 2's `Client.txt` log.
//!
//! - [`parse_line`] turns one log line into a [`LogLine`] with an optional [`LogEvent`].
//! - [`Tailer`] follows the file and returns new complete lines as the game writes them.
//! - [`locate`] finds the log in standalone and Steam installs.
//! - [`Session`] keeps a running summary (character, area, deaths, acts, passives, whispers).
//!
//! The log is the only game data source here: no memory reading, no injection.

mod event;
pub mod locate;
mod parse;
mod session;
mod tail;
mod trade;

pub use event::{ChatChannel, LogEvent};
pub use parse::{LogLine, Severity, parse_line};
pub use session::{
    ActTime, ActiveStay, Area, Character, DeathRecord, HISTORY_LIMIT, MapRun, Passive,
    RECENT_LIMIT, Session, TimedEvent, Whisper, act_of, is_map,
};
pub use tail::Tailer;
pub use trade::{TradeRequest, parse_trade_whisper};
