//! Screenshots and videos of the games (RF-66), without the database or any Android API: the
//! picture and video files of the capture folders, and the match of a file's time with the play
//! sessions. The core stores what this crate finds and answers the app.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use zl_config::captures as cfg;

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
    /// The stored name (`screenshot` or `video`).
    pub fn as_str(self) -> &'static str {
        match self {
            CaptureKind::Screenshot => "screenshot",
            CaptureKind::Video => "video",
        }
    }

    /// Reads a stored name back; anything but `video` is a screenshot.
    pub fn parse(text: &str) -> CaptureKind {
        if text == "video" {
            CaptureKind::Video
        } else {
            CaptureKind::Screenshot
        }
    }

    /// The kind of a file by its extension, `None` for a file that is neither.
    pub fn of_path(path: &Path) -> Option<CaptureKind> {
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

/// One file found in a capture folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFile {
    /// Absolute path.
    pub path: String,
    /// What it shows.
    pub kind: CaptureKind,
    /// When it was last written, Unix seconds (the time it was taken).
    pub taken_at: i64,
    /// Size in bytes.
    pub size: i64,
}

/// A session as the match needs it: the game, start and end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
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
pub fn game_at(spans: &[Span], t: i64, grace: i64) -> Option<i64> {
    spans
        .iter()
        .map(|s| (distance(s, t), s))
        .filter(|(d, _)| *d <= grace)
        .min_by_key(|(d, s)| (*d, -s.start))
        .map(|(_, s)| s.game_id)
}

/// The capture files of `dir` and of its subfolders one level down.
fn files_in(dir: &Path, depth: u8, out: &mut Vec<FoundFile>) {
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
        out.push(FoundFile {
            path: path.to_string_lossy().into_owned(),
            kind,
            taken_at,
            size: i64::try_from(meta.len()).unwrap_or(i64::MAX),
        });
    }
}

/// The capture files of the folders `roots` and of their subfolders one level down, at most
/// `MAX_CAPTURES_PER_SCAN`. A folder that does not exist gives nothing.
pub fn list_captures(roots: &[String]) -> Vec<FoundFile> {
    let mut out = Vec::new();
    for root in roots {
        files_in(Path::new(root), 1, &mut out);
    }
    out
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
