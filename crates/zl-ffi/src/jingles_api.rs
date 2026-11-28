//! The jingle half of the [`Core`] object (RF-52): give a game or a console a short sound, find
//! the one to play for a game, and the fade times of the music.

use zl_config::jingles::{MUSIC_FADE_IN_MS, MUSIC_FADE_OUT_MS};
use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

/// Who a jingle belongs to.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum JingleTarget {
    /// One game, by row id.
    Game {
        /// Row id.
        id: i64,
    },
    /// Every game of a console.
    Platform {
        /// Platform id (any alias).
        id: String,
    },
}

impl From<JingleTarget> for core::JingleTarget {
    /// One to one.
    fn from(t: JingleTarget) -> Self {
        match t {
            JingleTarget::Game { id } => core::JingleTarget::Game(id),
            JingleTarget::Platform { id } => core::JingleTarget::Platform(id),
        }
    }
}

mirror_record! {
    /// A jingle found for a game.
    JingleSource <=> core::JingleSource {
        /// Absolute path of the audio file.
        plain path: String,
        /// The file is the console's, not the game's.
        plain from_platform: bool,
    }
}

/// How long the music fades out when a game starts and in when the launcher returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct MusicFades {
    /// Fade out, milliseconds.
    pub out_ms: u32,
    /// Fade in, milliseconds.
    pub in_ms: u32,
}

#[uniffi::export]
impl Core {
    /// Gives `target` the audio file at `source` as its jingle.
    pub fn set_jingle(&self, target: JingleTarget, source: String) -> Res<()> {
        Ok(self.service().set_jingle(&target.into(), &source)?)
    }

    /// Takes the jingle of `target` away.
    pub fn clear_jingle(&self, target: JingleTarget) -> Res<()> {
        Ok(self.service().clear_jingle(&target.into())?)
    }

    /// Whether `target` has a jingle of its own.
    pub fn has_jingle(&self, target: JingleTarget) -> Res<bool> {
        Ok(self.service().has_jingle(&target.into())?)
    }

    /// The jingle to play for a game: its own, else its console's.
    pub fn jingle_for_game(&self, game_id: i64) -> Res<Option<JingleSource>> {
        Ok(self.service().jingle_for_game(game_id)?.map(Into::into))
    }

    /// The fade times of the launcher's music.
    pub fn music_fades(&self) -> MusicFades {
        MusicFades {
            out_ms: MUSIC_FADE_OUT_MS,
            in_ms: MUSIC_FADE_IN_MS,
        }
    }
}
