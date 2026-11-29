//! The widgets of the Home grid (RF-64): which ones the user turned on, in their order, and the
//! picks that need the library (a random game, a random screenshot).
//!
//! The choice is one settings value: the widget names, comma-separated, in order. A name the
//! app does not know (written by a newer version) is skipped, a repeated one kept once. The
//! random picks take a seed from the app, so the same seed gives the same pick (the Home asks
//! again only when it comes back to the front).

use crate::captures::CaptureKind;
use crate::error::CoreError;
use crate::types::GameEntry;
use crate::Service;

/// Settings key of the widgets turned on.
const KEY_HOME_WIDGETS: &str = "home.widgets";

/// A widget of the Home grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HomeWidget {
    /// The time and the date.
    Clock,
    /// The game played last, launched with A.
    LastPlayed,
    /// The covers of the games played last, opening the Recent folder.
    Recent,
    /// A game of the library picked at random, launched with A.
    RandomGame,
    /// The time played today.
    Today,
    /// A screenshot of the captures picked at random.
    Image,
}

impl HomeWidget {
    /// Every widget, in the order the settings list them.
    pub const ALL: [HomeWidget; 6] = [
        HomeWidget::Clock,
        HomeWidget::LastPlayed,
        HomeWidget::Recent,
        HomeWidget::RandomGame,
        HomeWidget::Today,
        HomeWidget::Image,
    ];

    /// The stored name.
    pub fn as_str(self) -> &'static str {
        match self {
            HomeWidget::Clock => "clock",
            HomeWidget::LastPlayed => "last_played",
            HomeWidget::Recent => "recent",
            HomeWidget::RandomGame => "random_game",
            HomeWidget::Today => "today",
            HomeWidget::Image => "image",
        }
    }

    /// Reads a stored name back.
    pub fn parse(text: &str) -> Option<HomeWidget> {
        HomeWidget::ALL
            .into_iter()
            .find(|w| w.as_str() == text.trim())
    }
}

/// The widgets a stored value names, in order, each once.
fn parse_list(text: &str) -> Vec<HomeWidget> {
    let mut out = Vec::new();
    for w in text.split(',').filter_map(HomeWidget::parse) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// The index `seed` picks among `len` items (a small mix so near seeds pick far apart).
fn pick(seed: u64, len: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let mixed = seed
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .rotate_left(31)
        .wrapping_mul(0xBF58_476D_1CE4_E5B9);
    Some((mixed % len as u64) as usize)
}

impl Service {
    /// The widgets turned on, in order (none until the user turns one on).
    pub fn home_widgets(&self) -> Result<Vec<HomeWidget>, CoreError> {
        let stored = self.db().setting(KEY_HOME_WIDGETS)?.unwrap_or_default();
        Ok(parse_list(&stored))
    }

    /// Stores the widgets turned on, in order; a repeated one is kept once.
    pub fn set_home_widgets(&self, widgets: &[HomeWidget]) -> Result<(), CoreError> {
        let mut seen: Vec<HomeWidget> = Vec::new();
        for w in widgets {
            if !seen.contains(w) {
                seen.push(*w);
            }
        }
        let text: Vec<&str> = seen.iter().map(|w| w.as_str()).collect();
        self.db().set_setting(KEY_HOME_WIDGETS, &text.join(","))?;
        Ok(())
    }

    /// A game of the library (hidden and missing ones left out) for `seed`, `None` when empty.
    pub fn random_game(&self, seed: u64) -> Result<Option<GameEntry>, CoreError> {
        let games: Vec<GameEntry> = self
            .games(None)?
            .into_iter()
            .filter(|g| !g.missing)
            .collect();
        Ok(pick(seed, games.len()).map(|i| games[i].clone()))
    }

    /// A screenshot of the captures for `seed`, `None` when there is none.
    pub fn random_screenshot(&self, seed: u64) -> Result<Option<String>, CoreError> {
        let shots: Vec<String> = self
            .captures(None)?
            .into_iter()
            .filter(|c| c.kind == CaptureKind::Screenshot)
            .map(|c| c.path)
            .collect();
        Ok(pick(seed, shots.len()).map(|i| shots[i].clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unknown and repeated names are dropped, the order kept.
    #[test]
    fn stored_list_reads_back_clean() {
        assert_eq!(
            parse_list("today, clock,weather,clock"),
            [HomeWidget::Today, HomeWidget::Clock]
        );
        assert!(parse_list("").is_empty());
        for w in HomeWidget::ALL {
            assert_eq!(HomeWidget::parse(w.as_str()), Some(w));
        }
    }

    /// A pick is inside the list, the same for the same seed, and spreads over the items.
    #[test]
    fn picks_are_stable_and_spread() {
        assert_eq!(pick(7, 0), None);
        assert_eq!(pick(7, 10), pick(7, 10));
        let hit: std::collections::HashSet<usize> = (0..50).filter_map(|s| pick(s, 5)).collect();
        assert_eq!(hit.len(), 5);
        assert!((0..50).filter_map(|s| pick(s, 3)).all(|i| i < 3));
    }
}
