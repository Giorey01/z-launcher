//! Screenshots and videos of the games (RF-66): the files of the capture folders, each put on
//! the game whose session it was taken in.
//!
//! The files and the match with the sessions come from `zl-captures`; here they are stored, a
//! capture the user assigned keeps its game, and the files that are gone are forgotten. A
//! capture with no session near it has no game until the user picks one.

use std::fs;

use zl_captures::{game_at, list_captures, Span};
use zl_config::captures as cfg;
use zl_db::CaptureRow;

pub use zl_captures::CaptureKind;

use crate::error::CoreError;
use crate::Service;

/// One screenshot or video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// Absolute path of the file.
    pub path: String,
    /// What it shows.
    pub kind: CaptureKind,
    /// When it was taken, Unix seconds.
    pub taken_at: i64,
    /// The game it belongs to, if any.
    pub game_id: Option<i64>,
    /// The user chose the game.
    pub manual: bool,
    /// The user marked it.
    pub favorite: bool,
}

/// What a scan did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CaptureScan {
    /// Files found in the folders.
    pub found: u32,
    /// Of those, the ones on a game.
    pub on_a_game: u32,
    /// Captures forgotten because their file is gone.
    pub removed: u32,
}

/// A stored row as a [`Capture`].
fn capture_of(row: CaptureRow) -> Capture {
    Capture {
        kind: CaptureKind::parse(&row.kind),
        path: row.path,
        taken_at: row.taken_at,
        game_id: row.game_id,
        manual: row.manual,
        favorite: row.favorite,
    }
}

impl Service {
    /// Scans `folders` (the configured ones when empty) and puts every capture the user did not
    /// assign on the game of its session.
    pub fn scan_captures(&self, folders: &[String]) -> Result<CaptureScan, CoreError> {
        let roots: Vec<String> = if folders.is_empty() {
            cfg::CAPTURE_FOLDERS.iter().map(|s| s.to_string()).collect()
        } else {
            folders.to_vec()
        };
        let found: Vec<CaptureRow> = list_captures(&roots)
            .into_iter()
            .map(|f| CaptureRow {
                path: f.path,
                kind: f.kind.as_str().to_string(),
                taken_at: f.taken_at,
                size: f.size,
                game_id: None,
                manual: false,
                favorite: false,
            })
            .collect();
        let refs: Vec<&str> = roots.iter().map(String::as_str).collect();
        let removed = self.db().sync_captures(&refs, &found)?;
        let spans = self.session_spans()?;
        let games: Vec<(String, Option<i64>)> = found
            .iter()
            .map(|c| {
                let game = game_at(&spans, c.taken_at, cfg::CAPTURE_SESSION_GRACE_SECS);
                (c.path.clone(), game)
            })
            .collect();
        self.db().set_capture_games(&games)?;
        let stored = self.db().captures()?;
        let on_a_game = stored
            .iter()
            .filter(|c| c.game_id.is_some() && found.iter().any(|f| f.path == c.path))
            .count();
        Ok(CaptureScan {
            found: u32::try_from(found.len()).unwrap_or(u32::MAX),
            on_a_game: u32::try_from(on_a_game).unwrap_or(u32::MAX),
            removed,
        })
    }

    /// Every session measured or entered on this device, as spans.
    fn session_spans(&self) -> Result<Vec<Span>, CoreError> {
        Ok(self
            .db()
            .sessions_since(0)?
            .into_iter()
            .map(|s| Span {
                game_id: s.game_id,
                start: s.started_at,
                end: s.ended_at,
            })
            .collect())
    }

    /// The captures of one game, or every capture when `game_id` is `None`; newest first.
    pub fn captures(&self, game_id: Option<i64>) -> Result<Vec<Capture>, CoreError> {
        let db = self.db();
        let rows = match game_id {
            Some(id) => db.game_captures(id)?,
            None => db.captures()?,
        };
        Ok(rows.into_iter().map(capture_of).collect())
    }

    /// Puts a capture on another game (or on none); a later scan keeps it there.
    pub fn move_capture(&self, path: &str, game_id: Option<i64>) -> Result<(), CoreError> {
        if let Some(id) = game_id {
            self.db().game(id)?.ok_or(CoreError::NotFound)?;
        }
        if !self.db().move_capture(path, game_id)? {
            return Err(CoreError::NotFound);
        }
        Ok(())
    }

    /// Marks or unmarks a capture.
    pub fn set_capture_favorite(&self, path: &str, favorite: bool) -> Result<(), CoreError> {
        if !self.db().set_capture_favorite(path, favorite)? {
            return Err(CoreError::NotFound);
        }
        Ok(())
    }

    /// Deletes the file of a capture and forgets it. A file already gone is only forgotten.
    pub fn delete_capture(&self, path: &str) -> Result<(), CoreError> {
        if self.db().captures()?.iter().all(|c| c.path != path) {
            return Err(CoreError::NotFound);
        }
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(CoreError::Io),
        }
        self.db().delete_capture(path)?;
        Ok(())
    }
}
