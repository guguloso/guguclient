//! Deletes old Roblox and launcher logs. Only `*.log` files directly inside
//! the two known log folders are considered.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use crate::services::running::system_logs_dir;
use crate::state::AppState;

fn clean_dir(dir: &Path, cutoff: SystemTime) -> (u64, u64) {
    let (mut files, mut bytes) = (0, 0);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        // `file_type`/`metadata` of a DirEntry do not follow links.
        let Ok(metadata) = entry.metadata() else { continue };
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // The launcher's own files are `gugu-rust.log.YYYY-MM-DD`.
        let is_log = name.ends_with(".log") || name.contains(".log.");
        if !metadata.is_file() || !is_log || !metadata.modified().is_ok_and(|m| m < cutoff) {
            continue;
        }
        // A log that is still open fails to delete on Windows; that is fine.
        if std::fs::remove_file(entry.path()).is_ok() {
            files += 1;
            bytes += metadata.len();
        }
    }
    (files, bytes)
}

pub fn clean(state: &AppState, days: u64) -> Value {
    let age = Duration::from_secs(days.max(1).saturating_mul(86_400));
    let Some(cutoff) = SystemTime::now().checked_sub(age) else {
        return json!({ "files": 0, "bytes": 0 });
    };
    let mut total = (0, 0);
    for dir in [system_logs_dir(), Some(state.paths.logs_dir.clone())].into_iter().flatten() {
        let (files, bytes) = clean_dir(&dir, cutoff);
        total = (total.0 + files, total.1 + bytes);
    }
    tracing::info!("[Tools] Removed {} old log files ({} bytes)", total.0, total.1);
    json!({ "files": total.0, "bytes": total.1 })
}

pub fn run_on_startup(state: &Arc<AppState>) {
    let days = state.settings.get("log-retention-days").and_then(|v| v.as_u64()).unwrap_or(0);
    if days == 0 {
        return;
    }
    let state = Arc::clone(state);
    tauri::async_runtime::spawn_blocking(move || clean(&state, days));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_old_logs() {
        let dir = std::env::temp_dir().join(format!("gugu-logs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("nested.log")).unwrap();
        for name in ["a_last.log", "gugu-rust.log.2026-01-01", "keep.txt"] {
            std::fs::write(dir.join(name), "12345").unwrap();
        }
        assert_eq!(clean_dir(&dir, SystemTime::now() - Duration::from_secs(60)), (0, 0));
        assert_eq!(clean_dir(&dir, SystemTime::now() + Duration::from_secs(60)), (2, 10));
        assert!(dir.join("keep.txt").exists() && dir.join("nested.log").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
