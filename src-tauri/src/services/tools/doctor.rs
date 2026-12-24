//! Self-check for "it does not open" reports. Read-only apart from one probe
//! file; the UI turns each `id` into text.

use std::time::Duration;

use serde_json::{json, Value};

use super::{flags, roblox_settings};
use crate::services::instances::{product_of, version_hash_of};
use crate::services::roblox_layout::is_version_installed;
use crate::state::AppState;

const TIMEOUT: Duration = Duration::from_secs(6);
const PROBES: [(&str, &str); 4] = [
    ("robloxApi", "https://users.roblox.com/v1/users/1"),
    ("robloxVersions", "https://clientsettingscdn.roblox.com/v2/client-version/WindowsPlayer"),
    ("robloxDownloads", "https://setup.rbxcdn.com/version"),
    ("updates", "https://api.github.com/repos/guguloso/guguclient/releases/latest"),
];

fn check(id: &str, status: &str, detail: impl std::fmt::Display) -> Value {
    json!({ "id": id, "status": status, "detail": detail.to_string() })
}

fn writable(state: &AppState) -> Value {
    let probe = state.paths.base.join(".gugu-probe.tmp");
    let result = std::fs::write(&probe, "ok").and_then(|()| std::fs::remove_file(&probe));
    match result {
        Ok(()) => check("dataFolder", "ok", state.paths.base.display()),
        Err(error) => check("dataFolder", "fail", error),
    }
}

async fn probe(id: &str, url: &str) -> Value {
    let request = reqwest::Client::new().get(url).timeout(TIMEOUT).header("user-agent", "GuguClient");
    match request.send().await {
        Ok(r) if r.status().is_success() => check(id, "ok", r.status().as_u16()),
        Ok(r) => check(id, "warn", format!("HTTP {}", r.status().as_u16())),
        Err(error) if error.is_timeout() => check(id, "fail", "timeout"),
        Err(error) => check(id, "fail", error.without_url()),
    }
}

pub async fn run(state: &AppState) -> Vec<Value> {
    let mut out = vec![writable(state)];
    let instances = state.instances.all(&state.paths.base);
    let missing: Vec<&str> = instances
        .iter()
        .filter(|i| !is_version_installed(&state.paths.base, version_hash_of(i), product_of(i)))
        .filter_map(|i| i.get("name").and_then(Value::as_str))
        .collect();
    out.push(if missing.is_empty() {
        check("instanceVersions", "ok", instances.len())
    } else {
        check("instanceVersions", "warn", missing.join(", "))
    });
    let account = state.auth.stored_cookie(None).is_some();
    out.push(check("account", if account { "ok" } else { "warn" }, ""));
    let locked = roblox_settings::snapshot()["locked"] == true;
    out.push(check("robloxSettingsLock", if locked { "info" } else { "ok" }, ""));

    let (allowed, probes) = tokio::join!(
        flags::allowlist(state, false),
        futures::future::join_all(PROBES.iter().map(|(id, url)| probe(id, url)))
    );
    out.push(match allowed {
        None => check("flags", "info", ""),
        Some(allowed) => {
            // The launcher itself writes the FPS flag on every launch.
            let ignored: std::collections::BTreeSet<&String> = instances
                .iter()
                .filter(|i| product_of(i) == "player")
                .filter_map(|i| i.get("fastFlags").and_then(Value::as_object))
                .flat_map(|f| f.keys())
                .filter(|name| *name != "DFIntTaskSchedulerTargetFps" && !allowed.contains(name))
                .collect();
            check("flags", if ignored.is_empty() { "ok" } else { "warn" }, ignored.len())
        }
    });
    out.extend(probes);
    out
}
