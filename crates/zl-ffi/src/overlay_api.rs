//! The overlay half of the [`Core`] object: the user's choices about the overlays shown during a
//! game, the day's play the Log overlay shows, and which platforms use both screens.

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_record! {
    /// One overlay of the settings page.
    OverlayChoice <=> core::OverlayChoice {
        /// The overlay's key: the Pod id, a colon, the overlay's own id.
        plain key: String,
        /// Whether the user wants it shown.
        plain on: bool,
    }
}
mirror_record! {
    /// One session of the day with the title of its game.
    TodaySession <=> core::TodaySession {
        /// The game.
        plain game_id: i64,
        /// Title of the game as the launcher shows it.
        plain title: String,
        /// Start, Unix seconds.
        plain started_at: i64,
        /// Seconds played.
        plain seconds: i64,
    }
}
mirror_record! {
    /// The play of the current day.
    TodayPlay <=> core::TodayPlay {
        /// Seconds played in all the sessions of the day.
        plain total_seconds: i64,
        /// The latest sessions, newest first.
        list sessions: TodaySession,
    }
}

/// The buttons the pad shortcut holds together to open the overlays, from the shared
/// configuration.
#[uniffi::export]
pub fn overlay_combo() -> Vec<crate::remap_api::RemapButton> {
    zl_config::overlay::OVERLAY_COMBO
        .iter()
        .filter_map(|name| core::PadButton::parse(name))
        .map(Into::into)
        .collect()
}

/// How long the buttons of the pad shortcut are held together before it opens the overlays, in
/// milliseconds, from the shared configuration.
#[uniffi::export]
pub fn overlay_combo_hold_ms() -> u64 {
    zl_config::overlay::OVERLAY_COMBO_HOLD_MS
}

#[uniffi::export]
impl Core {
    /// Whether overlays are on at all.
    pub fn overlays_enabled(&self) -> Res<bool> {
        Ok(self.service().overlays_enabled()?)
    }

    /// Turns overlays on or off as a whole.
    pub fn set_overlays_enabled(&self, enabled: bool) -> Res<()> {
        Ok(self.service().set_overlays_enabled(enabled)?)
    }

    /// The `known` overlays in the user's order, each with its switch.
    pub fn overlay_choices(&self, known: Vec<String>) -> Res<Vec<OverlayChoice>> {
        let choices = self.service().overlay_choices(&known)?;
        Ok(choices.into_iter().map(Into::into).collect())
    }

    /// Turns one overlay on or off.
    pub fn set_overlay_on(&self, key: String, on: bool) -> Res<()> {
        Ok(self.service().set_overlay_on(&key, on)?)
    }

    /// Moves one of the `known` overlays to `position` (0 is the first).
    pub fn move_overlay(&self, key: String, position: u32, known: Vec<String>) -> Res<()> {
        Ok(self
            .service()
            .move_overlay(&key, position as usize, &known)?)
    }

    /// Whether the games of a platform use both screens of a dual-screen handheld.
    pub fn platform_uses_both_screens(&self, platform: String) -> bool {
        self.service().platform_uses_both_screens(&platform)
    }

    /// The play of the day `now` (Unix seconds) falls in, in a time zone `utc_offset` seconds east
    /// of UTC.
    pub fn today_play(&self, now: i64, utc_offset: i64) -> Res<TodayPlay> {
        Ok(self.service().today_play(now, utc_offset)?.into())
    }
}
