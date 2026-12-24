//! Companion apps: programs the user wants open while playing (a crosshair, a
//! recorder, a music player…). Started once with the first Roblox client and,
//! when asked, closed with the last one.

use std::process::{Child, Command, Stdio};

use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::state::AppState;

#[derive(Default)]
pub struct Companions(Mutex<Vec<(String, bool, Child)>>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Companion {
    path: String,
    #[serde(default)]
    args: String,
    #[serde(default)]
    auto_close: bool,
    #[serde(default = "enabled")]
    enabled: bool,
}

fn enabled() -> bool {
    true
}

fn configured(state: &AppState) -> Vec<Companion> {
    let Some(Value::Array(items)) = state.settings.get("companion-apps") else { return Vec::new() };
    items.into_iter().filter_map(|item| serde_json::from_value(item).ok()).filter(|c: &Companion| c.enabled).collect()
}

/// Splits a command line on spaces, honouring double quotes.
fn split_args(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut current, mut quoted, mut started) = (String::new(), false, false);
    for c in line.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    out.push(std::mem::take(&mut current));
                }
                started = false;
            }
            c => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        out.push(current);
    }
    out
}

pub fn on_game_started(state: &AppState) {
    let mut running = state.tools.companions.0.lock();
    running.retain_mut(|(_, _, child)| matches!(child.try_wait(), Ok(None)));
    for companion in configured(state) {
        if running.iter().any(|(path, _, _)| *path == companion.path) {
            continue;
        }
        let program = std::path::Path::new(&companion.path);
        let mut command = Command::new(program);
        command.args(split_args(&companion.args)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        if let Some(dir) = program.parent().filter(|d| d.is_dir()) {
            command.current_dir(dir);
        }
        match command.spawn() {
            Ok(child) => running.push((companion.path, companion.auto_close, child)),
            Err(error) => tracing::warn!("[Tools] Could not start companion app {}: {error}", companion.path),
        }
    }
}

/// Called after a client exits; `players_left` counts the ones still open.
pub fn on_game_exited(state: &AppState, players_left: usize) {
    if players_left > 0 {
        return;
    }
    for (path, auto_close, mut child) in state.tools.companions.0.lock().drain(..) {
        if auto_close && matches!(child.try_wait(), Ok(None)) {
            tracing::info!("[Tools] Closing companion app {path}");
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Lets the user choose a program; `null` when cancelled.
pub async fn pick() -> Value {
    let picked = rfd::AsyncFileDialog::new().set_title("App").add_filter("EXE", &["exe"]).pick_file().await;
    let Some(file) = picked else { return Value::Null };
    let path = file.path();
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    json!({ "name": name, "path": path.display().to_string(), "args": "", "autoClose": true, "enabled": true })
}

#[cfg(test)]
mod tests {
    #[test]
    fn splits_command_lines() {
        assert_eq!(super::split_args(r#"-a "b c"  --x="1 2" """#), ["-a", "b c", "--x=1 2", ""]);
        assert!(super::split_args("   ").is_empty());
    }
}
