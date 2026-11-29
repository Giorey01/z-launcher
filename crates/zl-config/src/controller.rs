//! Gamepad input: how the left stick is turned into focus moves, and the right stick into scrolling.
//!
//! The values copy the feel of a held D-pad on Android (`ViewConfiguration`: a key repeats after
//! half a second, then every 50 ms), so a held stick and a held D-pad move the focus alike.

/// How far an axis must lean (0-1) before it counts as a press. Sticks rest near the centre and
/// drift a little, so the threshold is well above zero.
pub const STICK_PRESS_THRESHOLD: f32 = 0.55;
/// How far an axis must come back (0-1) before it counts as released. Lower than the press
/// threshold so a stick hovering around it does not flicker between pressed and released.
pub const STICK_RELEASE_THRESHOLD: f32 = 0.35;
/// Milliseconds between the first move and the first repeat of a held stick (as a held D-pad).
pub const STICK_REPEAT_DELAY_MS: u64 = 500;
/// Milliseconds between the repeats after the first one (as a held D-pad).
pub const STICK_REPEAT_RATE_MS: u64 = 50;
/// How far the right stick must lean (0-1) before it scrolls: below it a resting stick that
/// drifts does not move the page.
pub const SCROLL_DEAD_ZONE: f32 = 0.2;
/// Scrolling speed with the right stick pushed all the way, in dp per second (about two screens
/// of text a second on a handheld).
pub const SCROLL_MAX_DP_PER_S: f32 = 1600.0;
/// Exponent of the response curve between the dead zone and the edge: above 1 a light push
/// scrolls slowly for reading and a full push goes fast.
pub const SCROLL_CURVE: f32 = 2.0;
