//! Fetch a Path of Building code from a share link (pobb.in, pastebin).
//! Done in Rust because the webview cannot read those sites (CORS).

use std::{io::Read, time::Duration};

const TIMEOUT: Duration = Duration::from_secs(15);
/// Build codes are a few hundred KB at most.
const MAX_BYTES: u64 = 2 * 1024 * 1024;

/// Raw-text URL for a supported share link, or `None` for other sites.
pub fn raw_url(link: &str) -> Option<String> {
    let link = link.trim();
    let rest = link
        .strip_prefix("https://")
        .or_else(|| link.strip_prefix("http://"))?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host
        .strip_prefix("www.")
        .unwrap_or(host)
        .to_ascii_lowercase();
    let path = path
        .split(['?', '#'])
        .next()
        .unwrap_or("")
        .trim_end_matches('/');
    let id_ok = |id: &str| {
        !id.is_empty()
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };

    match host.as_str() {
        "pobb.in" => {
            let id = path.strip_suffix("/raw").unwrap_or(path);
            id_ok(id).then(|| format!("https://pobb.in/{id}/raw"))
        }
        "pastebin.com" => {
            let id = path.strip_prefix("raw/").unwrap_or(path);
            id_ok(id).then(|| format!("https://pastebin.com/raw/{id}"))
        }
        _ => None,
    }
}

#[tauri::command]
pub async fn fetch_pob_link(link: String) -> Result<String, String> {
    let url = raw_url(&link).ok_or("Link tidak didukung. Pakai pobb.in atau pastebin.com.")?;
    tauri::async_runtime::spawn_blocking(move || {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        let mut res = agent
            .get(&url)
            .call()
            .map_err(|e| format!("Gagal mengambil {url}: {e}"))?;
        let mut text = String::new();
        res.body_mut()
            .as_reader()
            .take(MAX_BYTES)
            .read_to_string(&mut text)
            .map_err(|e| format!("Gagal membaca isi link: {e}"))?;
        Ok(text.trim().to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_supported_links_to_raw_text() {
        assert_eq!(
            raw_url("https://pobb.in/AbC-12_x").as_deref(),
            Some("https://pobb.in/AbC-12_x/raw")
        );
        assert_eq!(
            raw_url(" https://pobb.in/AbC/raw/ ").as_deref(),
            Some("https://pobb.in/AbC/raw")
        );
        assert_eq!(
            raw_url("https://www.pastebin.com/XyZ123?foo=1").as_deref(),
            Some("https://pastebin.com/raw/XyZ123")
        );
        assert_eq!(
            raw_url("https://pastebin.com/raw/XyZ123").as_deref(),
            Some("https://pastebin.com/raw/XyZ123")
        );
    }

    #[test]
    fn rejects_other_sites_and_odd_ids() {
        assert_eq!(raw_url("https://example.com/abc"), None);
        assert_eq!(raw_url("https://pobb.in/"), None);
        assert_eq!(raw_url("https://pobb.in/../etc"), None);
        assert_eq!(raw_url("pobb.in/abc"), None);
    }
}
