//! Where a public server runs. Roblox does not publish it, so this asks the
//! community RoValra index (the source Froststrap uses). It receives the place
//! and server ids only, never an account or cookie, and only runs when the
//! player turned `server-regions` or `notify-server-region` on.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use serde_json::{json, Value};

use crate::state::AppState;

const DETAILS_URL: &str = "https://apis.rovalra.com/v1/servers/details";
const BATCH: usize = 50;
const MAX_SERVERS: usize = 200;
const MAX_CACHED: usize = 2000;
const TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct RegionCache(Mutex<HashMap<String, String>>);

fn label(server: &Value) -> Option<String> {
    let text = |key: &str| server.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
    let (city, area, country) = (text("city"), text("region_code").or(text("region")), text("country"));
    let mut parts: Vec<&str> = Vec::new();
    for part in [city, area.filter(|_| country.is_none()), country].into_iter().flatten() {
        if !parts.contains(&part) {
            parts.push(part);
        }
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn is_server_id(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// `{ serverId: "City, Country" }`; servers nobody has indexed are left out.
pub async fn lookup(state: &AppState, place: u64, servers: &[String]) -> HashMap<String, String> {
    if !(state.settings.get_bool("server-regions") || state.settings.get_bool("notify-server-region")) {
        return HashMap::new();
    }
    let mut out = HashMap::new();
    let mut missing: Vec<&str> = Vec::new();
    {
        let cache = state.tools.regions.0.lock();
        for id in servers.iter().take(MAX_SERVERS).filter(|id| is_server_id(id)) {
            match cache.get(id) {
                Some(region) => {
                    out.insert(id.clone(), region.clone());
                }
                None => missing.push(id),
            }
        }
    }
    for chunk in missing.chunks(BATCH) {
        let url = format!("{DETAILS_URL}?place_id={place}&server_ids={}", chunk.join("%2C"));
        // A separate client: the shared one carries Roblox session handling.
        let request = reqwest::Client::new().get(url).timeout(TIMEOUT).header("user-agent", concat!("GuguClient/", env!("CARGO_PKG_VERSION")));
        let response = match request.send().await.and_then(reqwest::Response::error_for_status) {
            Ok(response) => response.json::<Value>().await,
            Err(error) => Err(error),
        };
        let details = match response {
            Ok(details) => details,
            Err(error) => {
                tracing::warn!("[Tools] Server region lookup failed: {error}");
                break;
            }
        };
        for server in details.get("servers").and_then(Value::as_array).into_iter().flatten() {
            let id = server.get("server_id").and_then(Value::as_str);
            if let (Some(id), Some(region)) = (id, label(server)) {
                out.insert(id.to_owned(), region);
            }
        }
    }
    let mut cache = state.tools.regions.0.lock();
    if cache.len() > MAX_CACHED {
        cache.clear();
    }
    cache.extend(out.iter().map(|(k, v)| (k.clone(), v.clone())));
    out
}

/// Tells the player where the server they just joined is.
pub fn on_joined(state: &Arc<AppState>, place: u64, job: String) {
    if !state.settings.get_bool("notify-server-region") {
        return;
    }
    let state = Arc::clone(state);
    tauri::async_runtime::spawn(async move {
        let found = lookup(&state, place, std::slice::from_ref(&job)).await;
        let Some(region) = found.get(&job) else { return };
        let title = match state.language().as_str() {
            "pt-BR" => "Servidor encontrado",
            "es" => "Servidor encontrado",
            _ => "Connected to server",
        };
        crate::services::app::show_toast(&state, &json!({ "title": title, "body": region, "isDismissable": true }));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_labels() {
        assert_eq!(label(&json!({ "city": "São Paulo", "region_code": "SP", "country": "BR" })).unwrap(), "São Paulo, BR");
        assert_eq!(label(&json!({ "city": "Miami", "region_code": "FL" })).unwrap(), "Miami, FL");
        assert_eq!(label(&json!({ "city": "Singapore", "country": "Singapore" })).unwrap(), "Singapore");
        assert!(label(&json!({ "city": "", "country": null })).is_none());
        assert!(is_server_id("0123abcd-0123-0123-0123-0123456789ab"));
        assert!(!is_server_id("x&place_id=1"));
    }
}
