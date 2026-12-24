//! Roblox's in-game settings file (`%LOCALAPPDATA%\Roblox\GlobalBasicSettings_*.xml`):
//! the options behind the Esc menu. Only the values being changed are touched;
//! the rest of the file is written back byte for byte.
//!
//! Roblox holds these in memory and rewrites the file on exit, so edits are
//! refused while a client is open. Locking (read-only attribute) keeps them.

use std::path::{Path, PathBuf};

use regex::Regex;
use serde_json::{json, Map, Value};

use crate::services::roblox_layout::{matches_process_name, platform_config, process_list};

const PREFIX: &str = "GlobalBasicSettings_";
const BACKUP_SUFFIX: &str = ".gugu-backup";

type Failure = (&'static str, String);

#[derive(Clone, Copy)]
enum Kind {
    Bool,
    Int(i64, i64),
    Token(i64, i64),
    Float(f64, f64),
}

/// Editable settings: XML name, element type and accepted range.
const SETTINGS: [(&str, Kind); 13] = [
    ("FramerateCap", Kind::Int(-1, 1000)),
    ("SavedQualityLevel", Kind::Token(0, 10)),
    ("Fullscreen", Kind::Bool),
    ("VignetteEnabled", Kind::Bool),
    ("PerformanceStatsVisible", Kind::Bool),
    ("MasterVolume", Kind::Float(0.0, 1.0)),
    ("MouseSensitivity", Kind::Float(0.05, 10.0)),
    ("CameraYInverted", Kind::Bool),
    ("PreferredTransparency", Kind::Float(0.0, 1.0)),
    ("PreferredTextSize", Kind::Token(1, 4)),
    ("ReducedMotion", Kind::Bool),
    ("ChatVisible", Kind::Bool),
    ("PlayerNamesEnabled", Kind::Bool),
];

impl Kind {
    fn element(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Int(..) => "int",
            Self::Token(..) => "token",
            Self::Float(..) => "float",
        }
    }

    fn parse(self, text: &str) -> Option<Value> {
        let text = text.trim();
        match self {
            Self::Bool => text.parse::<bool>().ok().map(Value::from),
            Self::Int(..) | Self::Token(..) => text.parse::<i64>().ok().map(Value::from),
            Self::Float(..) => text.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::from),
        }
    }

    /// The XML text for a value, or `None` when it has the wrong type or range.
    fn render(self, value: &Value) -> Option<String> {
        match self {
            Self::Bool => value.as_bool().map(|b| b.to_string()),
            Self::Int(min, max) | Self::Token(min, max) => {
                value.as_i64().filter(|v| (min..=max).contains(v)).map(|v| v.to_string())
            }
            Self::Float(min, max) => {
                value.as_f64().filter(|v| (min..=max).contains(v)).map(|v| v.to_string())
            }
        }
    }
}

/// Newest schema wins (`_13`, `_14`…): Roblox bumps the suffix now and then.
fn newest_in(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let version: u32 = name.strip_prefix(PREFIX)?.strip_suffix(".xml")?.parse().ok()?;
            Some((version, entry.path()))
        })
        .max_by_key(|(version, _)| *version)
        .map(|(_, path)| path)
}

fn settings_file() -> Option<PathBuf> {
    newest_in(&dirs::data_local_dir()?.join("Roblox"))
}

fn backup_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(BACKUP_SUFFIX);
    PathBuf::from(name)
}

pub fn player_running() -> bool {
    let player = platform_config("player").process_name;
    process_list().iter().any(|p| matches_process_name(&p.name, player))
}

/// Byte range between `<Properties>` and `</Properties>` of `UserGameSettings`.
fn properties(xml: &str) -> Option<std::ops::Range<usize>> {
    let item = xml.find("class=\"UserGameSettings\"")?;
    let start = item + xml[item..].find("<Properties>")? + "<Properties>".len();
    let end = start + xml[start..].find("</Properties>")?;
    Some(start..end)
}

fn entry(key: &str) -> Regex {
    Regex::new(&format!(r#"(<[A-Za-z0-9]+\s+name="{key}"\s*>)([^<]*)(</[A-Za-z0-9]+>)"#)).expect("regex")
}

fn read_value(xml: &str, key: &str, kind: Kind) -> Option<Value> {
    let range = properties(xml)?;
    let caps = entry(key).captures(&xml[range])?;
    kind.parse(&caps[2])
}

fn write_value(xml: &str, key: &str, kind: Kind, text: &str) -> Option<String> {
    let range = properties(xml)?;
    let block = &xml[range.clone()];
    let updated = if entry(key).is_match(block) {
        entry(key).replace(block, |c: &regex::Captures| format!("{}{text}{}", &c[1], &c[3])).into_owned()
    } else {
        // Roblox writes a key only after the player touches that option once.
        let element = kind.element();
        let body = block.trim_end();
        format!("{body}\n\t\t\t<{element} name=\"{key}\">{text}</{element}>{}", &block[body.len()..])
    };
    Some(format!("{}{updated}{}", &xml[..range.start], &xml[range.end..]))
}

fn is_locked(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly())
}

fn set_readonly(path: &Path, readonly: bool) -> std::io::Result<()> {
    let mut permissions = std::fs::metadata(path)?.permissions();
    permissions.set_readonly(readonly);
    std::fs::set_permissions(path, permissions)
}

/// Replaces the file through a sibling temp file, keeping the lock as it was.
fn replace(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let locked = is_locked(path);
    let tmp = path.with_extension("xml.gugu.tmp");
    std::fs::write(&tmp, contents)?;
    if locked {
        set_readonly(path, false)?;
    }
    let result = std::fs::rename(&tmp, path);
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    if locked {
        set_readonly(path, true)?;
    }
    result
}

fn io_failure(error: std::io::Error) -> Failure {
    ("settingsWriteFailed", error.to_string())
}

fn editable_file() -> Result<PathBuf, Failure> {
    let path = settings_file().ok_or(("settingsMissing", String::from("GlobalBasicSettings not found")))?;
    if player_running() {
        return Err(("robloxRunning", "Close Roblox first".into()));
    }
    Ok(path)
}

pub fn snapshot() -> Value {
    let path = settings_file();
    let xml = path.as_deref().and_then(|p| std::fs::read_to_string(p).ok());
    let mut values = Map::new();
    if let Some(xml) = &xml {
        for (key, kind) in SETTINGS {
            values.insert(key.into(), read_value(xml, key, kind).unwrap_or(Value::Null));
        }
    }
    json!({
        "exists": xml.as_deref().is_some_and(|x| properties(x).is_some()),
        "locked": path.as_deref().is_some_and(is_locked),
        "hasBackup": path.as_deref().is_some_and(|p| backup_of(p).exists()),
        "robloxRunning": player_running(),
        "values": values,
    })
}

fn patched(xml: &str, patch: &Map<String, Value>) -> Result<String, Failure> {
    let mut xml = xml.to_owned();
    for (key, value) in patch {
        let (key, kind) = SETTINGS
            .into_iter()
            .find(|(name, _)| name == key)
            .ok_or_else(|| ("invalidValue", format!("Unknown setting '{key}'")))?;
        let text = kind.render(value).ok_or_else(|| ("invalidValue", format!("Invalid value for '{key}'")))?;
        xml = write_value(&xml, key, kind, &text).ok_or(("settingsMissing", String::from("Unexpected file format")))?;
    }
    Ok(xml)
}

pub fn apply(patch: &Map<String, Value>) -> Result<(), Failure> {
    let path = editable_file()?;
    let original = std::fs::read_to_string(&path).map_err(io_failure)?;
    let updated = patched(&original, patch)?;
    if updated == original {
        return Ok(());
    }
    let backup = backup_of(&path);
    if !backup.exists() {
        std::fs::write(&backup, &original).map_err(io_failure)?;
    }
    replace(&path, updated.as_bytes()).map_err(io_failure)
}

pub fn set_locked(locked: bool) -> Result<(), Failure> {
    let path = settings_file().ok_or(("settingsMissing", String::from("GlobalBasicSettings not found")))?;
    set_readonly(&path, locked).map_err(io_failure)
}

/// Puts back the copy taken before the first edit.
pub fn restore() -> Result<(), Failure> {
    let path = editable_file()?;
    let backup = backup_of(&path);
    let contents = std::fs::read(&backup).map_err(|_| ("noBackup", String::from("No backup to restore")))?;
    replace(&path, &contents).map_err(io_failure)?;
    let _ = std::fs::remove_file(&backup);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "<roblox version=\"4\">\r\n\t<Item class=\"Other\"><Properties><int name=\"FramerateCap\">1</int></Properties></Item>\r\n\t<Item class=\"UserGameSettings\" referent=\"RBX0\">\r\n\t\t<Properties>\r\n\t\t\t<int name=\"FramerateCap\">-1</int>\r\n\t\t\t<float name=\"MasterVolume\">0.800000012</float>\r\n\t\t\t<Vector2 name=\"MouseSensitivityFirstPerson\"><X>1</X><Y>1</Y></Vector2>\r\n\t\t</Properties>\r\n\t</Item>\r\n</roblox>";

    fn patch(value: Value) -> Map<String, Value> {
        value.as_object().cloned().unwrap()
    }

    #[test]
    fn edits_only_user_game_settings() {
        let out = patched(XML, &patch(json!({ "FramerateCap": 240 }))).unwrap();
        assert_eq!(out, XML.replace(">-1<", ">240<"));
        assert_eq!(read_value(&out, "FramerateCap", Kind::Int(-1, 1000)), Some(json!(240)));
    }

    #[test]
    fn creates_missing_keys_with_their_type() {
        let out = patched(XML, &patch(json!({ "ReducedMotion": true, "SavedQualityLevel": 7 }))).unwrap();
        assert!(out.contains("<bool name=\"ReducedMotion\">true</bool>"));
        assert!(out.contains("<token name=\"SavedQualityLevel\">7</token>"));
        assert!(out.contains("<Vector2 name=\"MouseSensitivityFirstPerson\"><X>1</X><Y>1</Y></Vector2>"));
        assert_eq!(out.matches("</Properties>").count(), 2);
    }

    #[test]
    fn rejects_bad_values_and_files() {
        assert_eq!(patched(XML, &patch(json!({ "MasterVolume": 3 }))).unwrap_err().0, "invalidValue");
        assert_eq!(patched(XML, &patch(json!({ "Fullscreen": "yes" }))).unwrap_err().0, "invalidValue");
        assert_eq!(patched(XML, &patch(json!({ "Nope": 1 }))).unwrap_err().0, "invalidValue");
        assert_eq!(patched("<roblox/>", &patch(json!({ "Fullscreen": true }))).unwrap_err().0, "settingsMissing");
    }

    #[test]
    fn follows_schema_bumps_and_survives_the_lock() {
        let dir = std::env::temp_dir().join(format!("gugu-gbs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["GlobalBasicSettings_9.xml", "GlobalBasicSettings_13.xml", "GlobalBasicSettings_backup.xml", "GlobalBasicSettings_13.xml.gugu-backup"] {
            std::fs::write(dir.join(name), XML).unwrap();
        }
        let path = newest_in(&dir).unwrap();
        assert!(path.ends_with("GlobalBasicSettings_13.xml"));
        set_readonly(&path, true).unwrap();
        replace(&path, b"new").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new");
        assert!(is_locked(&path));
        set_readonly(&path, false).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
