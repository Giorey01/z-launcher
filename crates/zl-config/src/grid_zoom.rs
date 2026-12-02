//! The zoom of the Home grid (RF-23): how many levels there are, how many columns each level
//! gives, and how far a pinch must go to change level.
//!
//! A level is a small whole number. A higher level shows more, smaller cells (zoomed out); level
//! 1 is the closest. The default level reproduces the grid as it was before the zoom existed.

/// Number of zoom levels; they are numbered from 1 to this value.
pub const LEVELS: u8 = 5;
/// Level a fresh install starts at. It is also the number of rows a single screen showed before
/// the zoom replaced that setting, so a stored row count carries over unchanged.
pub const DEFAULT_LEVEL: u8 = 3;
/// Range of the level, for clamping what is stored.
pub const LEVEL_RANGE: (u8, u8) = (1, LEVELS);

/// Columns of the folder grid (consoles, folders, widgets) at each level, from level 1 up. Level
/// 3 is the three columns the Home always had.
pub const FOLDER_COLUMNS: [u8; LEVELS as usize] = [1, 2, 3, 4, 6];
/// Columns of the game grid at each level, from level 1 up. Level 3 is the five columns the
/// game grid always had.
pub const GAME_COLUMNS: [u8; LEVELS as usize] = [3, 4, 5, 7, 10];

/// Factor a pinch must change the spread of the fingers by to move one level. Smaller means a
/// more sensitive pinch. A pinch that spreads the fingers by this factor goes one level closer,
/// one that brings them together by the same factor goes one level farther.
pub const PINCH_STEP_FACTOR: f32 = 1.3;
/// Smallest and largest scale the grid is drawn at while the fingers are still down: enough to
/// follow the fingers and show the change is coming, not enough to leave the screen.
pub const PINCH_PREVIEW_RANGE: (f32, f32) = (0.6, 1.6);
