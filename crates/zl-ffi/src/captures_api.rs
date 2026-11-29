//! The captures half of the [`Core`] object: the screenshots and videos of the games, put on
//! the game whose session they were taken in (RF-66).

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// What a capture shows.
    CaptureKind <=> core::CaptureKind { Screenshot, Video }
}
mirror_record! {
    /// One screenshot or video.
    Capture <=> core::Capture {
        /// Absolute path of the file.
        plain path: String,
        /// What it shows.
        plain kind: CaptureKind,
        /// When it was taken, Unix seconds.
        plain taken_at: i64,
        /// The game it belongs to.
        opt game_id: i64,
        /// The user chose the game.
        plain manual: bool,
        /// The user marked it.
        plain favorite: bool,
    }
}
mirror_record! {
    /// What a scan of the capture folders did.
    CaptureScan <=> core::CaptureScan {
        /// Files found.
        plain found: u32,
        /// Of those, the ones on a game.
        plain on_a_game: u32,
        /// Captures forgotten because their file is gone.
        plain removed: u32,
    }
}

#[uniffi::export]
impl Core {
    /// Scans the capture folders (`folders`, or the configured ones when empty) and matches
    /// the captures with the sessions. Reads the storage: call it off the main thread.
    pub fn scan_captures(&self, folders: Vec<String>) -> Res<CaptureScan> {
        Ok(self.service().scan_captures(&folders)?.into())
    }

    /// The captures of one game, or all when `game_id` is `None`; newest first.
    pub fn captures(&self, game_id: Option<i64>) -> Res<Vec<Capture>> {
        let rows = self.service().captures(game_id)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    /// Puts a capture on another game, or on none; a later scan keeps it there.
    pub fn move_capture(&self, path: String, game_id: Option<i64>) -> Res<()> {
        Ok(self.service().move_capture(&path, game_id)?)
    }

    /// Marks or unmarks a capture.
    pub fn set_capture_favorite(&self, path: String, favorite: bool) -> Res<()> {
        Ok(self.service().set_capture_favorite(&path, favorite)?)
    }

    /// Deletes the file of a capture and forgets it.
    pub fn delete_capture(&self, path: String) -> Res<()> {
        Ok(self.service().delete_capture(&path)?)
    }
}
