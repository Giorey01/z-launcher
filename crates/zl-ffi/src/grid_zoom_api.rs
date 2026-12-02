//! The zoom of the Home grid (RF-23): columns per level, the level a pinch or a button lands on,
//! and the order of the Home items kept for each level.

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

/// Columns of the Home grids at one zoom level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GridColumns {
    /// Columns of the folder grid (consoles, folders, widgets).
    pub folders: u8,
    /// Columns of the game grid.
    pub games: u8,
}

/// What the gesture needs besides the levels.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct GridZoomRange {
    /// Closest level (the first).
    pub closest: u8,
    /// Farthest level (the last).
    pub farthest: u8,
    /// Smallest scale the grid is drawn at while the fingers are down.
    pub preview_min: f32,
    /// Largest scale the grid is drawn at while the fingers are down.
    pub preview_max: f32,
}

/// The columns a zoom level gives; a level out of range counts as the nearest one.
#[uniffi::export]
pub fn grid_columns(level: u8) -> GridColumns {
    let c = core::grid_columns(level);
    GridColumns {
        folders: c.folders,
        games: c.games,
    }
}

/// The level a pinch ends on: it started at `start` and the spread of the fingers changed by
/// `scale` (above 1 goes closer, below 1 farther).
#[uniffi::export]
pub fn grid_level_for_pinch(start: u8, scale: f32) -> u8 {
    core::level_for_pinch(start, scale)
}

/// The level `delta` steps from `level` (negative is closer), held to the range.
#[uniffi::export]
pub fn grid_step_level(level: u8, delta: i8) -> u8 {
    core::step_level(level, delta)
}

/// The range of the levels and of the preview scale of a pinch.
#[uniffi::export]
pub fn grid_zoom_range() -> GridZoomRange {
    use zl_config::grid_zoom as cfg;
    GridZoomRange {
        closest: cfg::LEVEL_RANGE.0,
        farthest: cfg::LEVEL_RANGE.1,
        preview_min: cfg::PINCH_PREVIEW_RANGE.0,
        preview_max: cfg::PINCH_PREVIEW_RANGE.1,
    }
}

#[uniffi::export]
impl Core {
    /// The order saved for a zoom level, empty when that level has none.
    pub fn home_layout(&self, level: u8) -> Res<Vec<String>> {
        Ok(self.service().home_layout(level)?)
    }

    /// Saves the order of the Home items (folder ids and widget keys) for a zoom level; an empty
    /// list forgets it.
    pub fn set_home_layout(&self, level: u8, keys: Vec<String>) -> Res<()> {
        Ok(self.service().set_home_layout(level, &keys)?)
    }

    /// The Home items `current` in the order of a zoom level: the saved one, or `current`.
    pub fn arranged_home(&self, level: u8, current: Vec<String>) -> Res<Vec<String>> {
        Ok(self.service().arranged_home(level, &current)?)
    }
}
