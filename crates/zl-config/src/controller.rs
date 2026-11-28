//! Gamepad input: how the left stick is turned into focus moves.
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
