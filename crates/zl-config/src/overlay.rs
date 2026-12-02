//! Overlays shown while a game is in front (`docs/spec/overlay.md`): how many there can be, what
//! the settings start with and how much of the day's play the Log overlay lists.

/// Most overlays the launcher offers in the settings and draws on a surface. The dashboard is a
/// single column of compact views on a small screen, so more would not be readable; the extra ones
/// of a crowded build are simply not offered.
pub const MAX_OVERLAYS: usize = 8;

/// Whether overlays are on until the user turns them on. Off: a handheld that never asked for
/// them keeps showing the now playing screen on the second display while a game runs.
pub const OVERLAYS_ENABLED_DEFAULT: bool = false;

/// Longest id of an overlay the settings store, in bytes. The id is the Pod id, a colon and the
/// overlay's own id, both limited by the Pod contract; this keeps a bad one from filling the table.
pub const MAX_OVERLAY_KEY_BYTES: usize = 160;

/// Sessions of the day the Log overlay lists in its expanded view, newest first. The total of the
/// day counts all of them; the list only has to fit a panel.
pub const TODAY_SESSION_LIMIT: usize = 12;

/// The buttons the pad shortcut holds together to open the overlays during a game (RF-88), by
/// the names of the core's buttons. Select with the right stick press: few games use the pair.
pub const OVERLAY_COMBO: [&str; 2] = ["SELECT", "R3"];

/// How long the buttons of [`OVERLAY_COMBO`] must be held together, in milliseconds, before the
/// shortcut fires. A quick press of both stays shorter than this and is left to the game.
pub const OVERLAY_COMBO_HOLD_MS: u64 = 800;
