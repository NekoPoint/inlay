//! Per-game profiles: `games.toml` next to the exe maps an app's exe name to a profile. The app window
//! writes it; the overlay reads it each time another app comes forward.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};

const FILE: &str = "games.toml";

/// Exe name in lower case → profile name (file name without `.toml`).
pub type Games = BTreeMap<String, String>;

/// A missing or broken file means no games.
pub fn load(dir: &Path) -> Games {
    let Ok(text) = std::fs::read_to_string(dir.join(FILE)) else {
        return Games::new();
    };
    toml::from_str::<Games>(&text)
        .inspect_err(|e| tracing::warn!("invalid {FILE}: {e}"))
        .unwrap_or_default()
        .into_iter()
        .map(|(exe, profile)| (exe.to_lowercase(), profile))
        .collect()
}

pub fn save(dir: &Path, games: &Games) -> Result<()> {
    let body = toml::to_string(games).context("serialize games")?;
    let text = format!("# Which profile each game gets: \"game.exe\" = \"profile\"\n{body}");
    std::fs::write(dir.join(FILE), text).context("write games.toml")
}

/// What to show now that an app with `game` as its profile (if any) is in front.
/// `back` remembers the profile to return to once the game is left.
pub fn switch(game: Option<&str>, active: &str, back: &mut Option<String>) -> Option<String> {
    let next = match game {
        Some(profile) => {
            if profile != active {
                back.get_or_insert_with(|| active.to_owned());
            }
            Some(profile.to_owned())
        }
        None => back.take(),
    };
    next.filter(|p| p != active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_borrows_the_overlay_and_gives_it_back() {
        let mut back = None;
        assert_eq!(
            switch(Some("fps"), "default", &mut back),
            Some("fps".into())
        );
        // Another game: the way back stays the desktop profile.
        assert_eq!(switch(Some("moba"), "fps", &mut back), Some("moba".into()));
        assert_eq!(switch(None, "moba", &mut back), Some("default".into()));
        assert_eq!(switch(None, "default", &mut back), None);
        assert_eq!(switch(Some("default"), "default", &mut back), None);
        assert_eq!(back, None, "a game on the current profile changes nothing");
    }

    #[test]
    fn games_round_trip() {
        let dir = std::env::temp_dir().join(format!("inlay_games_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        save(&dir, &Games::from([("Game.EXE".into(), "fps".into())])).unwrap();
        assert_eq!(load(&dir).get("game.exe").map(String::as_str), Some("fps"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
