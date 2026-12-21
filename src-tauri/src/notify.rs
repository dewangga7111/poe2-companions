//! Push incoming whispers to the player's phone through a Discord webhook or ntfy.

use std::time::Duration;

use poe_log::Whisper;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::window::AppState;

const TIMEOUT: Duration = Duration::from_secs(10);
/// Discord rejects messages longer than this.
const DISCORD_MAX: usize = 2000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotifyWhen {
    Always,
    /// The game is not the focused window, or AFK mode is on.
    #[default]
    AwayOrUnfocused,
    AfkOnly,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifySettings {
    pub enabled: bool,
    pub when: NotifyWhen,
    pub discord_webhook: Option<String>,
    /// Full topic URL, such as `https://ntfy.sh/my-secret-topic`.
    pub ntfy_url: Option<String>,
}

pub fn should_notify(when: NotifyWhen, afk: bool, game_focused: Option<bool>) -> bool {
    match when {
        NotifyWhen::Always => true,
        NotifyWhen::AwayOrUnfocused => afk || game_focused != Some(true),
        NotifyWhen::AfkOnly => afk,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub title: String,
    pub body: String,
    pub is_trade: bool,
}

pub fn whisper_message(w: &Whisper) -> Message {
    let who = match &w.guild {
        Some(g) => format!("<{g}> {}", w.player),
        None => w.player.clone(),
    };
    match &w.trade {
        Some(t) => {
            let mut body = format!("{who} mau beli {}", t.item);
            if let Some(price) = &t.price {
                body += &format!(" seharga {price}");
            }
            if let Some(stash) = &t.stash {
                body += &format!("\nStash \"{stash}\"");
                if let (Some(left), Some(top)) = (t.left, t.top) {
                    body += &format!(" (kiri {left}, atas {top})");
                }
            }
            if let Some(note) = &t.note {
                body += &format!("\nCatatan: {note}");
            }
            Message {
                title: "PoE2: permintaan trade".into(),
                body,
                is_trade: true,
            }
        }
        None => Message {
            title: format!("PoE2: whisper dari {who}"),
            body: w.message.clone(),
            is_trade: false,
        },
    }
}

fn check_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") || url.starts_with("http://") {
        Ok(())
    } else {
        Err(format!("URL harus diawali https://: {url}"))
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .build()
        .into()
}

fn send_discord(url: &str, msg: &Message) -> Result<(), String> {
    check_url(url)?;
    let mut content = format!("**{}**\n{}", msg.title, msg.body);
    if content.len() > DISCORD_MAX {
        let mut cut = DISCORD_MAX - 3;
        while !content.is_char_boundary(cut) {
            cut -= 1;
        }
        content.truncate(cut);
        content += "...";
    }
    let payload = serde_json::json!({ "content": content });
    agent()
        .post(url)
        .send_json(&payload)
        .map(|_| ())
        .map_err(|e| format!("Discord: {e}"))
}

fn send_ntfy(url: &str, msg: &Message) -> Result<(), String> {
    check_url(url)?;
    agent()
        .post(url)
        .header("Title", &msg.title)
        .header(
            "Tags",
            if msg.is_trade {
                "moneybag"
            } else {
                "speech_balloon"
            },
        )
        .send(&msg.body)
        .map(|_| ())
        .map_err(|e| format!("ntfy: {e}"))
}

/// Send to every configured target. Blocking: call off the UI thread.
fn send_all(settings: &NotifySettings, msg: &Message) -> Result<usize, String> {
    let mut sent = 0;
    let mut errors = Vec::new();
    let targets = [
        (
            settings.discord_webhook.as_deref(),
            send_discord as fn(&str, &Message) -> _,
        ),
        (settings.ntfy_url.as_deref(), send_ntfy),
    ];
    for (url, send) in targets {
        let Some(url) = url.filter(|u| !u.trim().is_empty()) else {
            continue;
        };
        match send(url.trim(), msg) {
            Ok(()) => sent += 1,
            Err(e) => errors.push(e),
        }
    }
    if errors.is_empty() {
        Ok(sent)
    } else {
        Err(errors.join("; "))
    }
}

/// Called by the log watcher for whispers that arrived while the app was running.
pub fn on_new_whispers(app: &AppHandle, whispers: &[Whisper], afk: bool, focused: Option<bool>) {
    let settings = app
        .state::<AppState>()
        .settings
        .lock()
        .unwrap()
        .notify
        .clone();
    if !settings.enabled || !should_notify(settings.when, afk, focused) {
        return;
    }
    let messages: Vec<Message> = whispers
        .iter()
        .filter(|w| w.incoming)
        .map(whisper_message)
        .collect();
    if messages.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for msg in messages {
            if let Err(e) = send_all(&settings, &msg) {
                eprintln!("notification failed: {e}");
            }
        }
    });
}

#[tauri::command]
pub fn notify_settings(state: State<AppState>) -> NotifySettings {
    state.settings.lock().unwrap().notify.clone()
}

#[tauri::command]
pub fn set_notify_settings(state: State<AppState>, settings: NotifySettings) {
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        s.notify = settings;
        s.clone()
    };
    state.save(&snapshot);
}

/// Send a test message with the given (possibly unsaved) settings.
#[tauri::command]
pub async fn notify_test(settings: NotifySettings) -> Result<String, String> {
    let msg = Message {
        title: "PoE2 Companion".into(),
        body: "Notifikasi test berhasil.".into(),
        is_trade: false,
    };
    let sent = tauri::async_runtime::spawn_blocking(move || send_all(&settings, &msg))
        .await
        .map_err(|e| e.to_string())??;
    match sent {
        0 => Err("Belum ada Discord webhook atau URL ntfy.".into()),
        n => Ok(format!("Terkirim ke {n} tujuan.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whisper(msg: &str) -> Whisper {
        let line = format!("2026/12/14 10:00:00 1 a [INFO Client 1] {msg}");
        let mut session = poe_log::Session::default();
        session.apply(&poe_log::parse_line(&line).unwrap());
        session
            .whispers
            .pop_back()
            .expect("line should be a whisper")
    }

    #[test]
    fn when_rules() {
        use NotifyWhen::*;
        assert!(should_notify(Always, false, Some(true)));
        assert!(!should_notify(AwayOrUnfocused, false, Some(true)));
        assert!(should_notify(AwayOrUnfocused, false, Some(false)));
        assert!(should_notify(AwayOrUnfocused, false, None));
        assert!(should_notify(AwayOrUnfocused, true, Some(true)));
        assert!(!should_notify(AfkOnly, false, Some(false)));
        assert!(should_notify(AfkOnly, true, Some(true)));
    }

    #[test]
    fn trade_whisper_message() {
        let msg = whisper_message(&whisper(
            "@From <GLD> Buyer: Hi, I would like to buy your Gold Ring listed for 2 exalted in Standard (stash tab \"S\"; position: left 4, top 5) thanks",
        ));
        assert!(msg.is_trade);
        assert_eq!(
            msg.body,
            "<GLD> Buyer mau beli Gold Ring seharga 2 exalted\nStash \"S\" (kiri 4, atas 5)\nCatatan: thanks"
        );
    }

    #[test]
    fn plain_whisper_message() {
        let msg = whisper_message(&whisper("@From Friend: party?"));
        assert!(!msg.is_trade);
        assert_eq!(msg.title, "PoE2: whisper dari Friend");
        assert_eq!(msg.body, "party?");
    }

    #[test]
    fn bad_url_is_rejected_before_any_request() {
        assert!(check_url("ftp://x").is_err());
        assert!(check_url("https://ntfy.sh/topic").is_ok());
    }

    #[test]
    fn nothing_configured_sends_nothing() {
        assert_eq!(
            send_all(
                &NotifySettings::default(),
                &whisper_message(&whisper("@From A: b"))
            ),
            Ok(0)
        );
    }
}
