//! Desktop shortcuts that open one experience. They are `.url` files with a
//! `roblox://` link, so they go through whichever launcher handles Roblox links.

use serde_json::Value;

use crate::services::games;
use crate::state::AppState;

type Failure = (&'static str, String);

/// Accepts a place id or a `roblox.com/games/<id>` link.
fn parse_place(target: &str) -> Option<u64> {
    let target = target.trim();
    let digits = match target.split_once("/games/") {
        Some((host, rest)) if host.trim_end_matches('/').contains("roblox.com") => rest,
        Some(_) => return None,
        None => return target.parse().ok().filter(|id| *id > 0),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    digits[..end].parse().ok().filter(|id| *id > 0)
}

/// A game name as a Windows file name.
fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { ' ' } else { c })
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean: String = clean.chars().take(80).collect();
    clean.trim_matches(|c: char| c == '.' || c == ' ').to_owned()
}

fn contents(place: u64, icon: Option<&str>) -> String {
    let mut out = format!("[InternetShortcut]\r\nURL=roblox://experiences/start?placeId={place}\r\n");
    if let Some(icon) = icon {
        out.push_str(&format!("IconFile={icon}\r\nIconIndex=0\r\n"));
    }
    out
}

async fn game_name(state: &AppState, place: u64) -> Option<String> {
    let universe = games::universe_by_place(state, place).await?;
    let url = format!("https://games.roblox.com/v1/games?universeIds={universe}");
    let details: Value = state.roblox.get(&url).await.ok()?;
    details.pointer("/data/0/name").and_then(Value::as_str).map(str::to_owned)
}

pub async fn create(state: &AppState, target: &str) -> Result<String, Failure> {
    let place = parse_place(target).ok_or(("invalidPlace", String::from("Not a place id or link")))?;
    let desktop = dirs::desktop_dir().ok_or(("shortcutFailed", String::from("Desktop folder not found")))?;
    let name = game_name(state, place)
        .await
        .map(|n| file_name(&n))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| format!("Roblox {place}"));
    let icon = std::env::current_exe().ok().map(|p| p.display().to_string());
    std::fs::write(desktop.join(format!("{name}.url")), contents(place, icon.as_deref()))
        .map_err(|error| ("shortcutFailed", error.to_string()))?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_places_and_names() {
        assert_eq!(parse_place(" 920587237 "), Some(920_587_237));
        assert_eq!(parse_place("https://www.roblox.com/pt/games/189707/Natural-Disaster?x=1"), Some(189_707));
        assert_eq!(parse_place("https://evil.example/games/1"), None);
        assert_eq!(parse_place("0"), None);
        assert_eq!(parse_place("abc"), None);
        assert_eq!(file_name("[UPD] Blox: Fruits / <2>\r\nURL=x."), "[UPD] Blox Fruits 2 URL=x");
        assert_eq!(contents(5, None), "[InternetShortcut]\r\nURL=roblox://experiences/start?placeId=5\r\n");
    }
}
