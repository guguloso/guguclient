//! Turns Roblox's built-in screenshots and recordings off without touching
//! the client: a read-only placeholder file sits where Roblox would create
//! `Pictures\Roblox` and `Videos\Roblox`. Existing captures are moved to a
//! sibling folder and merged back when the block is lifted; nothing is deleted.

use std::io;
use std::path::{Path, PathBuf};

const BACKUP_SUFFIX: &str = " (captures backup)";

fn capture_paths() -> Vec<PathBuf> {
    [dirs::picture_dir(), dirs::video_dir()].into_iter().flatten().map(|d| d.join("Roblox")).collect()
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn path_blocked(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.permissions().readonly())
}

/// `base`, `base (2)`, `base (3)`… — the first name not taken.
fn free_name(base: &Path) -> PathBuf {
    if !base.exists() {
        return base.to_path_buf();
    }
    (2..).map(|i| sibling(base, &format!(" ({i})"))).find(|p| !p.exists()).expect("unbounded")
}

fn block(path: &Path) -> io::Result<()> {
    if path_blocked(path) {
        return Ok(());
    }
    let mut moved = None;
    if path.is_dir() {
        if std::fs::read_dir(path)?.next().is_some() {
            let backup = free_name(&sibling(path, BACKUP_SUFFIX));
            std::fs::rename(path, &backup)?;
            moved = Some(backup);
        } else {
            std::fs::remove_dir(path)?;
        }
    }
    let placeholder = std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|file| {
        let mut permissions = file.metadata()?.permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(path, permissions)
    });
    if placeholder.is_err() {
        // Roblox may have recreated the folder meanwhile; do not strand the captures.
        if let Some(backup) = moved.filter(|_| !path.exists()) {
            let _ = std::fs::rename(backup, path);
        }
    }
    placeholder
}

fn merge(from: &Path, into: &Path) -> io::Result<()> {
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let mut target = into.join(entry.file_name());
        if target.exists() {
            let source = entry.path();
            let stem = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let extension = source.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            target = (1..).map(|i| into.join(format!("{stem} (restored {i}){extension}"))).find(|p| !p.exists()).expect("unbounded");
        }
        std::fs::rename(entry.path(), target)?;
    }
    std::fs::remove_dir(from)
}

fn unblock(path: &Path) -> io::Result<()> {
    if path_blocked(path) && std::fs::metadata(path)?.len() == 0 {
        let mut permissions = std::fs::metadata(path)?.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(path, permissions)?;
        std::fs::remove_file(path)?;
    }
    let base = sibling(path, BACKUP_SUFFIX);
    let numbered = (2..).map(|i| sibling(&base, &format!(" ({i})"))).take_while(|p| p.exists());
    let backups: Vec<PathBuf> = std::iter::once(base.clone()).filter(|p| p.exists()).chain(numbered).collect();
    for backup in backups {
        if path.exists() {
            merge(&backup, path)?;
        } else {
            std::fs::rename(&backup, path)?;
        }
    }
    Ok(())
}

pub fn is_blocked() -> bool {
    let paths = capture_paths();
    !paths.is_empty() && paths.iter().all(|p| path_blocked(p))
}

/// All paths or none: a failure while blocking undoes what was applied.
pub fn set_blocked(blocked: bool) -> Result<(), String> {
    let mut applied: Vec<PathBuf> = Vec::new();
    for path in capture_paths() {
        let result = if blocked { block(&path) } else { unblock(&path) };
        if let Err(error) = result {
            tracing::warn!("[Tools] Capture block failed at {}: {error}", path.display());
            if blocked {
                for done in &applied {
                    let _ = unblock(done);
                }
            }
            return Err(format!("{}: {error}", path.display()));
        }
        applied.push(path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_keeps_every_capture() {
        let root = std::env::temp_dir().join(format!("gugu-block-{}", uuid::Uuid::new_v4()));
        let path = root.join("Roblox");
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("a.png"), "first").unwrap();
        block(&path).unwrap();
        assert!(path_blocked(&path));
        block(&path).unwrap();

        // Roblox (or the user) recreated the folder, then the block ran again.
        unblock(&path).unwrap();
        assert_eq!(std::fs::read_to_string(path.join("a.png")).unwrap(), "first");
        let stale = sibling(&path, BACKUP_SUFFIX);
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("a.png"), "older").unwrap();
        block(&path).unwrap();
        unblock(&path).unwrap();
        let mut texts: Vec<String> = std::fs::read_dir(&path).unwrap().map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap()).collect();
        texts.sort();
        assert_eq!(texts, ["first", "older"]);
        assert!(!stale.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
