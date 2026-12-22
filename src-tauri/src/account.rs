//! Official PoE account API through OAuth 2 (authorization code + PKCE, public client).
//!
//! GGG registers every client by hand and is not taking new applications at
//! the moment, so the client id comes from the settings: without one the page
//! explains this and nothing is sent. The redirect is a loopback listener on
//! `127.0.0.1:<port>/callback`, which must match the registered redirect URI.
//!
//! Tokens are kept in `account.json` in the app data directory. Public clients
//! get a 10 hour access token and a 7 day refresh token.

use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State};

use crate::{
    history::{CharacterSnapshot, HistoryState, SkillSetup},
    trade::blocking,
    window::AppState,
};

const AUTHORIZE_URL: &str = "https://www.pathofexile.com/oauth/authorize";
const TOKEN_URL: &str = "https://www.pathofexile.com/oauth/token";
const API: &str = "https://api.pathofexile.com";
const SCOPES: &str = "account:profile account:characters";
const LOGIN_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountSettings {
    /// Client id registered with GGG. Empty = the account features are off.
    pub client_id: String,
    /// Port of the registered redirect URI `http://127.0.0.1:<port>/callback`.
    pub redirect_port: u16,
    /// Contact GGG asks for in the User-Agent (an email or a URL).
    pub contact: String,
}

impl Default for AccountSettings {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            redirect_port: 8080,
            contact: String::new(),
        }
    }
}

impl AccountSettings {
    fn redirect_uri(&self) -> String {
        format!("http://127.0.0.1:{}/callback", self.redirect_port)
    }

    /// `OAuth {clientId}/{version} (contact: {contact})`, the format GGG asks for.
    fn user_agent(&self) -> String {
        format!(
            "OAuth {}/{} (contact: {})",
            self.client_id,
            env!("CARGO_PKG_VERSION"),
            self.contact
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
    /// Unix seconds.
    expires_at: u64,
    username: String,
    scope: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: Option<u64>,
    refresh_token: Option<String>,
    #[serde(default)]
    username: String,
    #[serde(default)]
    scope: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AccountStatus {
    pub configured: bool,
    pub username: Option<String>,
    /// Unix seconds when the access token runs out.
    pub expires_at: Option<u64>,
    pub redirect_uri: String,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn random_url_safe(bytes: usize) -> Result<String, String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| e.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// PKCE S256: base64url(sha256(verifier)) without padding.
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => match s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(v) => {
                    out.push(v);
                    i += 2;
                }
                None => out.push(b'%'),
            },
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn authorize_url(settings: &AccountSettings, state: &str, verifier: &str) -> String {
    format!(
        "{AUTHORIZE_URL}?client_id={}&response_type=code&scope={}&state={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256",
        encode(&settings.client_id),
        encode(SCOPES),
        encode(state),
        encode(&settings.redirect_uri()),
        challenge(verifier),
    )
}

/// The `code` from the redirect request line, after checking `state`.
fn parse_callback(request_line: &str, state: &str) -> Result<String, String> {
    let target = request_line
        .split_whitespace()
        .nth(1)
        .ok_or("Permintaan callback tidak dikenal.")?;
    let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
    let mut code = None;
    let mut got_state = None;
    let mut error = None;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k {
            "code" => code = Some(decode(v)),
            "state" => got_state = Some(decode(v)),
            "error" => error = Some(decode(v)),
            "error_description" => error = Some(decode(v)),
            _ => {}
        }
    }
    if let Some(e) = error {
        return Err(format!("Login ditolak: {e}"));
    }
    if got_state.as_deref() != Some(state) {
        return Err("State OAuth tidak cocok; login dibatalkan.".into());
    }
    code.ok_or_else(|| "Callback tanpa code.".into())
}

/// Wait for the browser to come back to the loopback listener.
fn wait_for_code(listener: &TcpListener, state: &str) -> Result<String, String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + LOGIN_TIMEOUT;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let text = String::from_utf8_lossy(&buf[..n]);
                let line = text.lines().next().unwrap_or("");
                if !line.contains("/callback") {
                    // a favicon request or similar: answer and keep waiting
                    let _ =
                        stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n");
                    continue;
                }
                let result = parse_callback(line, state);
                let body = match &result {
                    Ok(_) => "Login berhasil. Kembali ke PoE2 Companion; tab ini boleh ditutup."
                        .to_owned(),
                    Err(e) => format!("Login gagal: {e}"),
                };
                let page = format!(
                    "<!doctype html><meta charset=utf-8><title>PoE2 Companion</title><body style=\"font:16px sans-serif;background:#0b0a09;color:#e8dcc4;padding:40px\">{body}</body>"
                );
                let _ = stream.write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
                        page.len()
                    )
                    .as_bytes(),
                );
                return result;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() > deadline {
                    return Err("Login tidak selesai dalam 5 menit.".into());
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

fn http_error(e: ureq::Error) -> String {
    match e {
        ureq::Error::StatusCode(401) => "Token tidak berlaku lagi; login ulang.".into(),
        ureq::Error::StatusCode(403) => "Akses ditolak (scope atau client id).".into(),
        ureq::Error::StatusCode(404) => "Tidak ditemukan.".into(),
        ureq::Error::StatusCode(429) => {
            "Terlalu banyak permintaan; coba lagi sebentar lagi.".into()
        }
        other => other.to_string(),
    }
}

fn token_request(settings: &AccountSettings, form: &[(&str, &str)]) -> Result<Token, String> {
    let mut resp = ureq::post(TOKEN_URL)
        .header("User-Agent", settings.user_agent())
        .send_form(form.iter().copied())
        .map_err(http_error)?;
    let t: TokenResponse = resp.body_mut().read_json().map_err(|e| e.to_string())?;
    Ok(Token {
        access_token: t.access_token,
        refresh_token: t.refresh_token,
        // public clients: 10 hours when the response leaves it out
        expires_at: now() + t.expires_in.unwrap_or(36_000),
        username: t.username,
        scope: t.scope,
    })
}

fn token_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("account.json"))
}

fn load_token(app: &AppHandle) -> Option<Token> {
    let text = fs::read_to_string(token_path(app).ok()?).ok()?;
    serde_json::from_str(&text).ok()
}

fn save_token(app: &AppHandle, token: &Token) -> Result<(), String> {
    let path = token_path(app)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(token).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

fn settings(app: &AppHandle) -> AccountSettings {
    app.state::<AppState>()
        .settings
        .lock()
        .unwrap()
        .account
        .clone()
}

/// A token that is still valid, refreshed when it runs out within a minute.
fn valid_token(app: &AppHandle, s: &AccountSettings) -> Result<Token, String> {
    let token = load_token(app).ok_or("Belum login.")?;
    if token.expires_at > now() + 60 {
        return Ok(token);
    }
    let refresh = token
        .refresh_token
        .as_deref()
        .ok_or("Token habis; login ulang.")?;
    let mut fresh = token_request(
        s,
        &[
            ("client_id", s.client_id.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
        ],
    )
    .map_err(|e| format!("Gagal memperbarui token ({e}); login ulang."))?;
    if fresh.username.is_empty() {
        fresh.username = token.username;
    }
    save_token(app, &fresh)?;
    Ok(fresh)
}

fn api_get(app: &AppHandle, path: &str) -> Result<Value, String> {
    let s = settings(app);
    let token = valid_token(app, &s)?;
    let mut resp = ureq::get(&format!("{API}{path}"))
        .header("User-Agent", s.user_agent())
        .header("Authorization", &format!("Bearer {}", token.access_token))
        .call()
        .map_err(http_error)?;
    resp.body_mut().read_json().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn account_settings(state: State<AppState>) -> AccountSettings {
    state.settings.lock().unwrap().account.clone()
}

#[tauri::command]
pub fn set_account_settings(state: State<AppState>, account: AccountSettings) {
    let snapshot = {
        let mut s = state.settings.lock().unwrap();
        s.account = AccountSettings {
            client_id: account.client_id.trim().to_owned(),
            contact: account.contact.trim().to_owned(),
            ..account
        };
        s.clone()
    };
    state.save(&snapshot);
}

#[tauri::command]
pub fn account_status(app: AppHandle) -> AccountStatus {
    let s = settings(&app);
    let token = load_token(&app);
    AccountStatus {
        configured: !s.client_id.is_empty(),
        username: token.as_ref().map(|t| t.username.clone()),
        expires_at: token.map(|t| t.expires_at),
        redirect_uri: s.redirect_uri(),
    }
}

/// Open the GGG login in the browser and wait for the redirect. Returns the account name.
#[tauri::command]
pub async fn account_login(app: AppHandle) -> Result<String, String> {
    let s = settings(&app);
    if s.client_id.is_empty() {
        return Err("Isi client id dulu.".into());
    }
    blocking(move || {
        let listener = TcpListener::bind(("127.0.0.1", s.redirect_port))
            .map_err(|e| format!("Port {} tidak bisa dipakai: {e}", s.redirect_port))?;
        let state = random_url_safe(24)?;
        let verifier = random_url_safe(48)?;
        tauri_plugin_opener::open_url(authorize_url(&s, &state, &verifier), None::<&str>)
            .map_err(|e| format!("Tidak bisa membuka browser: {e}"))?;
        let code = wait_for_code(&listener, &state)?;
        let redirect = s.redirect_uri();
        let token = token_request(
            &s,
            &[
                ("client_id", s.client_id.as_str()),
                ("grant_type", "authorization_code"),
                ("code", code.as_str()),
                ("redirect_uri", redirect.as_str()),
                ("scope", SCOPES),
                ("code_verifier", verifier.as_str()),
            ],
        )?;
        save_token(&app, &token)?;
        Ok(token.username)
    })
    .await
}

#[tauri::command]
pub fn account_logout(app: AppHandle) -> Result<(), String> {
    match fs::remove_file(token_path(&app)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// `GET /character/poe2`: the account's PoE2 characters (`characters` array).
#[tauri::command]
pub async fn account_characters(app: AppHandle) -> Result<Value, String> {
    blocking(move || {
        let v = api_get(&app, "/character/poe2")?;
        Ok(v.get("characters").cloned().unwrap_or(Value::Array(vec![])))
    })
    .await
}

/// Skills (with their supports) and allocated passives of an API character.
fn snapshot_of(character: &Value, taken_at: String) -> Option<CharacterSnapshot> {
    let level = u32::try_from(character.get("level")?.as_u64()?).ok()?;
    let name_of = |item: &Value| {
        item.get("typeLine")
            .or_else(|| item.get("baseType"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let skills = character
        .get("skills")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|gem| SkillSetup {
                    name: name_of(gem),
                    supports: gem
                        .get("socketedItems")
                        .and_then(Value::as_array)
                        .map(|s| s.iter().map(name_of).collect())
                        .unwrap_or_default(),
                })
                .filter(|s| !s.name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let passives = character
        .pointer("/passives/hashes")
        .and_then(Value::as_array)
        .map(|h| {
            h.iter()
                .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect()
        })
        .unwrap_or_default();
    Some(CharacterSnapshot {
        level,
        taken_at,
        skills,
        passives,
    })
}

/// `GET /character/poe2/<name>`: equipment, skills and passives of one character.
/// Each look is also kept as the snapshot for the character's level.
#[tauri::command]
pub async fn account_character(app: AppHandle, name: String) -> Result<Value, String> {
    blocking(move || {
        let v = api_get(&app, &format!("/character/poe2/{}", encode(&name)))?;
        let character = v
            .get("character")
            .filter(|c| !c.is_null())
            .cloned()
            .ok_or("Karakter tidak ditemukan.")?;
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        if let (Some(h), Some(snap)) =
            (&app.state::<HistoryState>().0, snapshot_of(&character, now))
            && let Err(e) = h.save_snapshot(&name, &snap)
        {
            eprintln!("snapshot {name}: {e}");
        }
        Ok(character)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_challenge_is_base64url_sha256() {
        // computed separately with Python's hashlib
        assert_eq!(
            challenge("poe2-companion-test-verifier-0123456789-abcdefghijklmnopqrstu"),
            "mndHVxak7uHOwtwSWJLLtEucuaxjFVDmyd5RzXdr5OI"
        );
        let v = random_url_safe(48).unwrap();
        assert_eq!(v.len(), 64);
        assert!(
            v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
    }

    #[test]
    fn authorize_url_has_every_parameter() {
        let s = AccountSettings {
            client_id: "myapp".into(),
            redirect_port: 8123,
            contact: String::new(),
        };
        let url = authorize_url(&s, "st", "verifier");
        assert!(url.starts_with("https://www.pathofexile.com/oauth/authorize?client_id=myapp&"));
        assert!(url.contains("&response_type=code&"));
        assert!(url.contains("&scope=account%3Aprofile%20account%3Acharacters&"));
        assert!(url.contains("&redirect_uri=http%3A%2F%2F127.0.0.1%3A8123%2Fcallback&"));
        assert!(url.contains(&format!("&code_challenge={}&", challenge("verifier"))));
        assert!(url.ends_with("&code_challenge_method=S256"));
    }

    #[test]
    fn callback_checks_state_and_errors() {
        let line = "GET /callback?code=a%2Fb&state=st HTTP/1.1";
        assert_eq!(parse_callback(line, "st").unwrap(), "a/b");
        assert!(parse_callback(line, "other").unwrap_err().contains("State"));
        let denied = "GET /callback?error=access_denied&state=st HTTP/1.1";
        assert!(
            parse_callback(denied, "st")
                .unwrap_err()
                .contains("access_denied")
        );
        assert!(parse_callback("GET /callback?state=st HTTP/1.1", "st").is_err());
    }

    #[test]
    fn percent_decoding_handles_edges() {
        assert_eq!(decode("a+b%20c"), "a b c");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("%zz"), "%zz");
    }

    #[test]
    fn user_agent_follows_ggg_format() {
        let s = AccountSettings {
            client_id: "myapp".into(),
            redirect_port: 8080,
            contact: "me@example.com".into(),
        };
        assert_eq!(
            s.user_agent(),
            format!(
                "OAuth myapp/{} (contact: me@example.com)",
                env!("CARGO_PKG_VERSION")
            )
        );
    }

    #[test]
    fn snapshot_reads_skills_supports_and_passives() {
        let character = serde_json::json!({
            "name": "Hero",
            "level": 31,
            "skills": [
                { "typeLine": "Falling Thunder", "socketedItems": [
                    { "typeLine": "Martial Tempo" }, { "baseType": "Fist of War" }
                ] },
                { "baseType": "Herald of Ice" },
                { "nothing": true }
            ],
            "passives": { "hashes": [10364, 59915] }
        });
        let s = snapshot_of(&character, "2026-12-14 10:00:00".into()).unwrap();
        assert_eq!(s.level, 31);
        assert_eq!(s.skills.len(), 2);
        assert_eq!(s.skills[0].supports, ["Martial Tempo", "Fist of War"]);
        assert_eq!(s.skills[1].name, "Herald of Ice");
        assert_eq!(s.passives, [10364, 59915]);
        assert!(snapshot_of(&serde_json::json!({}), String::new()).is_none());
    }
}
