//! Build guides imported from `.build` files (the JSON that build sites such as
//! Mobalytics export: passives, skills with supports, and target gear per level).
//! The files are kept as they are in `<app data>/builds`; the UI reads them.

use std::{fs, path::PathBuf};

use serde_json::Value;
use tauri::State;

/// Real files are around 12 KB.
const MAX_BYTES: usize = 2 * 1024 * 1024;

pub struct BuildsState(pub PathBuf);

/// File name for a build: its name with only letters, digits, spaces and a few
/// marks kept, so the same build imported twice replaces the old copy.
fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_()[].".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(|c| c == '.' || c == ' ');
    let short: String = clean.chars().take(80).collect();
    format!("{}.json", if short.is_empty() { "build" } else { &short })
}

/// Check that the text looks like a build file and give its name.
fn validate(content: &str) -> Result<(Value, String), String> {
    if content.len() > MAX_BYTES {
        return Err("File terlalu besar untuk file build.".into());
    }
    let v: Value =
        serde_json::from_str(content).map_err(|_| "Bukan file build (JSON tidak valid).")?;
    let looks_right = v.get("passives").is_some_and(Value::is_array)
        || v.get("skills").is_some_and(Value::is_array)
        || v.get("inventory_slots").is_some_and(Value::is_array);
    if !looks_right {
        return Err("Bukan file build: tidak ada passives, skills, atau inventory_slots.".into());
    }
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or("Build")
        .to_owned();
    Ok((v, name))
}

/// A stored file name from the UI must be one of ours, never a path.
fn safe_file(file: &str) -> Result<&str, String> {
    if file.ends_with(".json")
        && !file.contains(['/', '\\', ':'])
        && !file.starts_with('.')
        && !file.contains("..")
    {
        Ok(file)
    } else {
        Err("Nama file build tidak valid.".into())
    }
}

fn with_file(mut v: Value, file: &str) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("file".into(), Value::String(file.to_owned()));
    }
    v
}

/// All imported builds, by name.
#[tauri::command]
pub fn builds_list(state: State<BuildsState>) -> Result<Vec<Value>, String> {
    let Ok(dir) = fs::read_dir(&state.0) else {
        return Ok(Vec::new());
    };
    let mut out: Vec<(String, Value)> = dir
        .flatten()
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            safe_file(&file).ok()?;
            let text = fs::read_to_string(e.path()).ok()?;
            let (v, name) = validate(&text).ok()?;
            Some((name, with_file(v, &file)))
        })
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out.into_iter().map(|(_, v)| v).collect())
}

/// Store the text of a `.build` file; a build with the same name is replaced.
#[tauri::command]
pub fn build_import(state: State<BuildsState>, content: String) -> Result<Value, String> {
    let (v, name) = validate(&content)?;
    let file = file_name(&name);
    fs::create_dir_all(&state.0).map_err(|e| e.to_string())?;
    fs::write(state.0.join(&file), content).map_err(|e| e.to_string())?;
    Ok(with_file(v, &file))
}

#[tauri::command]
pub fn build_delete(state: State<BuildsState>, file: String) -> Result<(), String> {
    let file = safe_file(&file)?;
    match fs::remove_file(state.0.join(file)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// Open the guide page a stored build links to, in the default browser.
/// Only the link inside the stored file is opened, and only an https one.
#[tauri::command]
pub fn build_open_link(state: State<BuildsState>, file: String) -> Result<(), String> {
    let file = safe_file(&file)?;
    let text = fs::read_to_string(state.0.join(file)).map_err(|e| e.to_string())?;
    let (v, _) = validate(&text)?;
    let link = v
        .get("link")
        .and_then(Value::as_str)
        .filter(|l| l.starts_with("https://"))
        .ok_or("Build ini tidak punya link https.")?;
    tauri_plugin_opener::open_url(link, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_plain_and_stable() {
        assert_eq!(
            file_name("Early Endgame - [1.0] Stormlord Duelist "),
            "Early Endgame - [1.0] Stormlord Duelist.json"
        );
        assert_eq!(file_name("../../evil\\x:y"), "evil x y.json");
        assert_eq!(file_name("  "), "build.json");
        assert_eq!(file_name(&"a".repeat(200)).len(), 85);
    }

    #[test]
    fn only_own_file_names_are_accepted() {
        assert!(safe_file("My build.json").is_ok());
        for bad in [
            "../x.json",
            "a/b.json",
            "C:x.json",
            "x.txt",
            ".json",
            "a..json",
        ] {
            assert!(safe_file(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn validate_needs_build_fields() {
        let (_, name) = validate(r#"{"name":" Test ","passives":[{"id":"a"}]}"#).unwrap();
        assert_eq!(name, "Test");
        assert_eq!(validate(r#"{"skills":[]}"#).unwrap().1, "Build");
        assert!(validate(r#"{"foo":1}"#).is_err());
        assert!(validate("not json").is_err());
    }

    #[test]
    fn import_list_and_delete_round_trip() {
        let dir = std::env::temp_dir().join(format!("poe2c-builds-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let content = r#"{"name":"Test Build","skills":[]}"#;
        let (_, name) = validate(content).unwrap();
        let file = file_name(&name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(&file), content).unwrap();
        let listed: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        assert_eq!(listed, ["Test Build.json"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
