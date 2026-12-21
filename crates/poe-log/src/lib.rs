//! Read Path of Exile 2's `Client.txt` log.
//!
//! - [`parse_line`] turns one log line into a [`LogLine`] with an optional [`LogEvent`].
//! - [`Tailer`] follows the file and returns new complete lines as the game writes them.
//! - [`locate`] finds the log in standalone and Steam installs.
//! - [`Session`] keeps a running summary (character, area, deaths, passives).
//!
//! The log is the only game data source here: no memory reading, no injection.

mod event;
pub mod locate;
mod parse;
mod session;
mod tail;

pub use event::{ChatChannel, LogEvent};
pub use parse::{LogLine, Severity, parse_line};
pub use session::{Area, Character, Passive, RECENT_LIMIT, Session, TimedEvent};
pub use tail::Tailer;
