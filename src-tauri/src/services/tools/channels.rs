//! Extra Roblox deployment channels on top of the built-in list. A channel is
//! saved only after Roblox answers for it.

use serde_json::{json, Value};

use crate::services::versions;
use crate::state::AppState;

const SETTING: &str = "custom-channels";
const MAX_CHANNELS: usize = 20;

pub fn list(state: &AppState) -> Vec<String> {
    let stored = state.settings.get(SETTING);
    let items = stored.as_ref().and_then(Value::as_array).into_iter().flatten();
    items.filter_map(Value::as_str).filter(|n| is_valid(n)).map(str::to_owned).collect()
}

fn is_valid(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub async fn add(state: &AppState, name: &str) -> Result<String, (&'static str, String)> {
    let name = name.trim();
    if !is_valid(name) {
        return Err(("invalidChannel", "Letters, numbers, - and _ only".into()));
    }
    let mut names = list(state);
    let known = versions::is_builtin_channel(name) || names.iter().any(|n| n.eq_ignore_ascii_case(name));
    if known || names.len() >= MAX_CHANNELS {
        return Err(("channelExists", name.into()));
    }
    let latest = versions::latest_version(state, name, "player")
        .await
        .map_err(|error| ("channelUnavailable", error.to_string()))?;
    names.push(name.to_owned());
    state.settings.set(SETTING, json!(names)).map_err(|error| ("channelUnavailable", error.to_string()))?;
    Ok(latest.version)
}

#[cfg(test)]
mod tests {
    #[test]
    fn channel_names() {
        assert!(super::is_valid("zflag-test_1"));
        for bad in ["", "a b", "../x", "a/b", &"x".repeat(65)] {
            assert!(!super::is_valid(bad), "{bad}");
        }
    }
}
