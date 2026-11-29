//! Screenshots and videos of the games (RF-66): the files of the capture folders, each put on
//! the game whose session it was taken in.
//!
//! A scan lists the pictures and videos of the folders (and of their subfolders, one level
//! down), dated by the time the file was last written, and drops the files that are gone. Each
//! capture the user did not assign goes to the game of the session that holds its time, give or
//! take `CAPTURE_SESSION_GRACE_SECS`; when two sessions are that close, the one whose span is
//! nearest wins. A capture with no session near it has no game until the user picks one.

use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use zl_config::captures as cfg;
use zl_db::CaptureRow;

use crate::error::CoreError;
use crate::Service;

/// Extensions of the pictures, lower case. A format fact.
const PICTURES: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
/// Extensions of the videos, lower case. A format fact.
const VIDEOS: [&str; 3] = ["mp4", "webm", "mkv"];

/// What a capture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureKind {
    /// A picture.
    Screenshot,
    /// A recording.
    Video,
}

impl CaptureKind {
    /// The stored name.
    fn as_str(self) -> &'static str {
        match self {
            CaptureKind::Screenshot => "screenshot",
            CaptureKind::Video => "video",
        }
    }

    /// The kind of a file by its extension, `None` for a file that is neither.
    fn of_path(path: &Path) -> Option<CaptureKind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        if PICTURES.contains(&ext.as_str()) {
            Some(CaptureKind::Screenshot)
        } else if VIDEOS.contains(&ext.as_str()) {
            Some(CaptureKind::Video)
        } else {
            None
        }
    }
}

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

/// A session as the match needs it: the game, start and end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Span {
    /// The game.
    pub game_id: i64,
    /// Start, Unix seconds.
    pub start: i64,
    /// End, Unix seconds.
    pub end: i64,
}

/// How far `t` is from the span (0 inside it).
fn distance(span: &Span, t: i64) -> i64 {
    if t < span.start {
        span.start - t
    } else if t > span.end {
        t - span.end
    } else {
        0
    }
}

/// The game of the session nearest to `t` within `grace` seconds, if any.
pub(crate) fn game_at(spans: &[Span], t: i64, grace: i64) -> Option<i64> {
    spans
        .iter()
        .map(|s| (distance(s, t), s))
        .filter(|(d, _)| *d <= grace)
        .min_by_key(|(d, s)| (*d, -s.start))
        .map(|(_, s)| s.game_id)
}

/// The capture files of `dir` and of its subfolders one level down.
fn files_in(dir: &Path, depth: u8, out: &mut Vec<CaptureRow>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= cfg::MAX_CAPTURES_PER_SCAN {
            return;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_dir() {
            if depth > 0 {
                files_in(&path, depth - 1, out);
            }
            continue;
        }
        let Some(kind) = CaptureKind::of_path(&path) else {
            continue;
        };
        let taken_at = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        out.push(CaptureRow {
            path: path.to_string_lossy().into_owned(),
            kind: kind.as_str().to_string(),
            taken_at,
            size: i64::try_from(meta.len()).unwrap_or(i64::MAX),
            game_id: None,
            manual: false,
            favorite: false,
        });
    }
}

/// A stored row as a [`Capture`].
fn capture_of(row: CaptureRow) -> Capture {
    Capture {
        kind: if row.kind == "video" {
            CaptureKind::Video
        } else {
            CaptureKind::Screenshot
        },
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
        let mut found = Vec::new();
        for root in &roots {
            files_in(Path::new(root), 1, &mut found);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A session of `game` from `start` to `end`.
    fn span(game_id: i64, start: i64, end: i64) -> Span {
        Span {
            game_id,
            start,
            end,
        }
    }

    /// Inside a session wins; just after the end still counts; too far is no game.
    #[test]
    fn time_inside_or_near_a_session() {
        let spans = [span(1, 1000, 2000), span(2, 2500, 3000)];
        assert_eq!(game_at(&spans, 1500, 120), Some(1));
        assert_eq!(game_at(&spans, 2100, 120), Some(1));
        assert_eq!(game_at(&spans, 2450, 120), Some(2));
        assert_eq!(game_at(&spans, 2250, 120), None);
        assert_eq!(game_at(&[], 1500, 120), None);
    }

    /// Of two sessions near the time, the nearest one wins.
    #[test]
    fn nearest_session_wins() {
        let spans = [span(1, 1000, 2000), span(2, 2060, 2600)];
        assert_eq!(game_at(&spans, 2050, 120), Some(2));
        assert_eq!(game_at(&spans, 2020, 120), Some(1));
    }

    /// Pictures and videos are told by extension, in any case; other files are not captures.
    #[test]
    fn kinds_by_extension() {
        assert_eq!(
            CaptureKind::of_path(Path::new("/a/Shot.PNG")),
            Some(CaptureKind::Screenshot)
        );
        assert_eq!(
            CaptureKind::of_path(Path::new("/a/rec.mp4")),
            Some(CaptureKind::Video)
        );
        assert_eq!(CaptureKind::of_path(Path::new("/a/notes.txt")), None);
    }
}
