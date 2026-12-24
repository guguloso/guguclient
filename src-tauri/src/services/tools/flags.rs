//! FastFlag helpers: Roblox's own allowlist, imports from other launchers and
//! named profiles shared by every instance.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use base64::Engine;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};

use crate::error::{AppError, AppResult};
use crate::services::roblox_layout::{read_json, write_json};
use crate::state::AppState;

const ALLOWLIST_TTL: Duration = Duration::from_secs(600);
const ALLOWLIST_PATH: &str = "/v2/settings/application/PCDesktopClient";
const ALLOWLIST_HOSTS: [&str; 2] = ["https://clientsettingscdn.roblox.com", "https://clientsettings.roblox.com"];
const MAX_IMPORT_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PROFILES: usize = 50;
/// Bloxstrap-family launchers keep the same file in the same place.
const LAUNCHERS: [&str; 5] = ["Bloxstrap", "Corestrap", "Fishstrap", "Froststrap", "ExploitStrap"];

#[derive(Default)]
pub struct AllowlistCache(Mutex<Option<(Instant, Vec<String>)>>);

/// `DFStringAllowedPublicFlags` is base64 JSON: `{ "Allowed": [names] }`.
fn parse_allowlist(settings: &Value) -> Option<Vec<String>> {
    let encoded = settings.pointer("/applicationSettings/DFStringAllowedPublicFlags")?.as_str()?;
    let decoded = base64::engine::general_purpose::STANDARD.decode(encoded.trim()).ok()?;
    let payload: Value = serde_json::from_slice(&decoded).ok()?;
    let names: Option<Vec<String>> = payload.get("Allowed")?.as_array()?.iter().map(|n| n.as_str().map(str::to_owned)).collect();
    names.filter(|n| !n.is_empty())
}

/// Names Roblox accepts locally; `null` when the list cannot be read (the UI
/// must then say "unknown" instead of guessing).
pub async fn allowlist(state: &AppState, refresh: bool) -> Option<Vec<String>> {
    if !refresh {
        if let Some((at, names)) = state.tools.allowlist.0.lock().as_ref() {
            if at.elapsed() < ALLOWLIST_TTL {
                return Some(names.clone());
            }
        }
    }
    for host in ALLOWLIST_HOSTS {
        let response = state.roblox.http().get(format!("{host}{ALLOWLIST_PATH}")).header("cookie", "").send().await;
        let Ok(response) = response.and_then(reqwest::Response::error_for_status) else { continue };
        let Ok(settings) = response.json::<Value>().await else { continue };
        if let Some(names) = parse_allowlist(&settings) {
            *state.tools.allowlist.0.lock() = Some((Instant::now(), names.clone()));
            return Some(names);
        }
    }
    tracing::warn!("[Tools] Roblox FastFlag allowlist unavailable");
    None
}

/// A flat `{ name: scalar }` object, optionally wrapped in `applicationSettings`.
fn parse_flags(text: &str) -> Result<Map<String, Value>, String> {
    let text = text.trim_start_matches('\u{feff}');
    let mut value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    if let Some(inner) = value.get_mut("applicationSettings") {
        value = inner.take();
    }
    let Value::Object(flags) = value else { return Err("Expected a JSON object with flags".into()) };
    for (name, value) in &flags {
        let valid_name = !name.is_empty() && name.len() <= 200 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !valid_name || !(value.is_string() || value.is_number() || value.is_boolean()) {
            return Err(format!("Invalid flag '{}'", name.chars().take(80).collect::<String>()));
        }
    }
    Ok(flags)
}

fn read_flags(path: &Path) -> Result<Map<String, Value>, String> {
    let size = std::fs::metadata(path).map_err(|error| error.to_string())?.len();
    if size > MAX_IMPORT_BYTES {
        return Err("File is too large".into());
    }
    parse_flags(&std::fs::read_to_string(path).map_err(|error| error.to_string())?)
}

fn launcher_file(name: &str) -> Option<PathBuf> {
    let base = dirs::data_local_dir()?.join(name);
    Some(base.join("Modifications").join("ClientSettings").join("ClientAppSettings.json"))
}

/// Launchers on this PC that have flags to import.
pub fn sources() -> Vec<Value> {
    LAUNCHERS
        .iter()
        .filter_map(|name| {
            let flags = read_flags(&launcher_file(name)?).ok()?;
            (!flags.is_empty()).then(|| json!({ "name": name, "count": flags.len() }))
        })
        .collect()
}

/// From a known launcher, or from a file the user picks (`None` = cancelled).
pub async fn import(source: Option<&str>) -> Result<Option<Map<String, Value>>, String> {
    let path = match source {
        Some(name) if LAUNCHERS.contains(&name) => launcher_file(name).ok_or("Folder not found")?,
        Some(_) => return Err("Unknown launcher".into()),
        None => {
            let picked = rfd::AsyncFileDialog::new().set_title("FastFlags").add_filter("JSON", &["json"]).pick_file().await;
            match picked {
                Some(file) => file.path().to_path_buf(),
                None => return Ok(None),
            }
        }
    };
    read_flags(&path).map(Some)
}

// ---------------------------------------------------------------- profiles

fn profiles_file(state: &AppState) -> PathBuf {
    state.paths.settings_dir.join("flag-profiles.json")
}

pub fn profiles(state: &AppState) -> BTreeMap<String, Map<String, Value>> {
    read_json(&profiles_file(state)).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

fn store(state: &AppState, profiles: BTreeMap<String, Map<String, Value>>) -> AppResult<BTreeMap<String, Map<String, Value>>> {
    write_json(&profiles_file(state), &serde_json::to_value(&profiles)?)?;
    Ok(profiles)
}

pub fn save_profile(state: &AppState, name: &str, values: Map<String, Value>) -> AppResult<BTreeMap<String, Map<String, Value>>> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(AppError::msg("Invalid profile name"));
    }
    let mut all = profiles(state);
    if !all.contains_key(name) && all.len() >= MAX_PROFILES {
        return Err(AppError::msg("Too many profiles"));
    }
    all.insert(name.to_owned(), values);
    store(state, all)
}

pub fn delete_profile(state: &AppState, name: &str) -> AppResult<BTreeMap<String, Map<String, Value>>> {
    let mut all = profiles(state);
    all.remove(name);
    store(state, all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_allowlist_payload() {
        let encoded = base64::engine::general_purpose::STANDARD.encode(r#"{"Allowed":["DFFlagDisableDPIScale","FFlagDebugSkyGray"]}"#);
        let settings = json!({ "applicationSettings": { "DFStringAllowedPublicFlags": encoded } });
        assert_eq!(parse_allowlist(&settings).unwrap(), ["DFFlagDisableDPIScale", "FFlagDebugSkyGray"]);
        assert!(parse_allowlist(&json!({ "applicationSettings": {} })).is_none());
        assert!(parse_allowlist(&json!({ "applicationSettings": { "DFStringAllowedPublicFlags": "@@" } })).is_none());
    }

    #[test]
    fn validates_imports() {
        let flags = parse_flags("\u{feff}{\"FFlagDebugSkyGray\":\"True\",\"DFIntX\":3}").unwrap();
        assert_eq!(flags.len(), 2);
        assert_eq!(parse_flags(r#"{"applicationSettings":{"FFlagA":true}}"#).unwrap()["FFlagA"], true);
        assert!(parse_flags("[1]").is_err());
        assert!(parse_flags(r#"{"FFlagA":{"x":1}}"#).is_err());
        assert!(parse_flags(r#"{"FFlag A":1}"#).is_err());
    }
}
