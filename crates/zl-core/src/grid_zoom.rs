//! The zoom of the Home grid (RF-23): the columns each level gives, the level a pinch lands on,
//! and the order of the Home items kept for each level.
//!
//! The numbers (levels, columns, pinch factor) are in `zl_config::grid_zoom`. The order of a
//! level is one settings value: the item keys (a folder id or a widget name) one per line. A key
//! no longer on the Home is skipped when the order is applied, and an item missing from the
//! saved order goes after the others in the order the Home gave it. A level with nothing saved
//! uses the order the Home has now, so zooming never shuffles what the user has not arranged.

use zl_config::grid_zoom as cfg;

use crate::error::CoreError;
use crate::Service;

/// Settings key prefix of the order of one level (the level number follows).
const KEY_LAYOUT: &str = "home.layout.";

/// Columns of the Home grids at one zoom level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridColumns {
    /// Columns of the folder grid (consoles, folders, widgets).
    pub folders: u8,
    /// Columns of the game grid.
    pub games: u8,
}

/// `level` held to the range of the levels.
pub fn clamp_level(level: u8) -> u8 {
    level.clamp(cfg::LEVEL_RANGE.0, cfg::LEVEL_RANGE.1)
}

/// The columns `level` gives (a level out of range counts as the nearest one).
pub fn grid_columns(level: u8) -> GridColumns {
    let at = usize::from(clamp_level(level) - cfg::LEVEL_RANGE.0);
    GridColumns {
        folders: cfg::FOLDER_COLUMNS[at],
        games: cfg::GAME_COLUMNS[at],
    }
}

/// The level `delta` steps from `level` (negative is closer), held to the range.
pub fn step_level(level: u8, delta: i8) -> u8 {
    let moved = i16::from(clamp_level(level)) + i16::from(delta);
    clamp_level(moved.clamp(0, i16::from(u8::MAX)) as u8)
}

/// The level a pinch ends on: it started at `start` and the spread of the fingers changed by
/// `scale` (above 1 spreading, closer; below 1 pinching, farther). One level per
/// [`cfg::PINCH_STEP_FACTOR`], rounded to the nearest, so a small movement changes nothing. A
/// scale that is not a positive number leaves the level alone.
pub fn level_for_pinch(start: u8, scale: f32) -> u8 {
    if !(scale.is_finite() && scale > 0.0) {
        return clamp_level(start);
    }
    let levels = f32::from(cfg::LEVELS);
    let steps = (scale.ln() / cfg::PINCH_STEP_FACTOR.ln()).round();
    step_level(start, (-steps).clamp(-levels, levels) as i8)
}

/// `current` (the Home items now, in their order) arranged by `saved`: the saved keys still on
/// the Home first, in the saved order, then the new ones in their current order.
pub fn arrange(saved: &[String], current: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(current.len());
    for key in saved {
        if current.contains(key) && !out.contains(key) {
            out.push(key.clone());
        }
    }
    for key in current {
        if !out.contains(key) {
            out.push(key.clone());
        }
    }
    out
}

impl Service {
    /// The order saved for `level`, empty when the user has not arranged that level.
    pub fn home_layout(&self, level: u8) -> Result<Vec<String>, CoreError> {
        let key = format!("{KEY_LAYOUT}{}", clamp_level(level));
        let stored = self.db().setting(&key)?.unwrap_or_default();
        Ok(stored
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect())
    }

    /// Saves the order of the Home items for `level`; an empty list forgets it.
    pub fn set_home_layout(&self, level: u8, keys: &[String]) -> Result<(), CoreError> {
        let key = format!("{KEY_LAYOUT}{}", clamp_level(level));
        self.db().set_setting(&key, &keys.join("\n"))?;
        Ok(())
    }

    /// The Home items `current` in the order of `level`: the saved one, or `current` itself.
    pub fn arranged_home(&self, level: u8, current: &[String]) -> Result<Vec<String>, CoreError> {
        Ok(arrange(&self.home_layout(level)?, current))
    }
}
