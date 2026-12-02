//! Repository: the screenshots and videos of the games (RF-66).

use rusqlite::{params, Row};

use crate::db::Db;
use crate::error::DbError;

/// One capture as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureRow {
    /// Absolute path of the file.
    pub path: String,
    /// `screenshot` or `video`.
    pub kind: String,
    /// When it was taken, Unix seconds.
    pub taken_at: i64,
    /// Size in bytes.
    pub size: i64,
    /// The game it belongs to, if any.
    pub game_id: Option<i64>,
    /// The user chose the game.
    pub manual: bool,
    /// The user marked it.
    pub favorite: bool,
}

/// Columns of [`CaptureRow`] in the order [`capture_from_row`] reads them.
const CAPTURE_COLUMNS: &str = "path, kind, taken_at, size, game_id, manual, favorite";

/// Maps a row selected with [`CAPTURE_COLUMNS`].
fn capture_from_row(row: &Row<'_>) -> rusqlite::Result<CaptureRow> {
    Ok(CaptureRow {
        path: row.get(0)?,
        kind: row.get(1)?,
        taken_at: row.get(2)?,
        size: row.get(3)?,
        game_id: row.get(4)?,
        manual: row.get(5)?,
        favorite: row.get(6)?,
    })
}

impl Db {
    /// Every capture, newest first.
    pub fn captures(&self) -> Result<Vec<CaptureRow>, DbError> {
        let sql = format!("SELECT {CAPTURE_COLUMNS} FROM captures ORDER BY taken_at DESC, path");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], capture_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The captures of one game, newest first.
    pub fn game_captures(&self, game_id: i64) -> Result<Vec<CaptureRow>, DbError> {
        let sql = format!(
            "SELECT {CAPTURE_COLUMNS} FROM captures WHERE game_id = ?1 ORDER BY taken_at DESC, path"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![game_id], capture_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Stores what a scan found, in one transaction: a new file is added, a known one keeps its
    /// game and marks unless the file changed (`taken_at` or `size`); files under `roots` that
    /// the scan did not find are removed. Matched games go in with [`Db::set_capture_games`].
    pub fn sync_captures(&self, roots: &[&str], found: &[CaptureRow]) -> Result<u32, DbError> {
        self.transaction::<u32, DbError>(|db| {
            let mut add = db.conn.prepare_cached(
                "INSERT INTO captures (path, kind, taken_at, size) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(path) DO UPDATE SET kind = excluded.kind,
                     taken_at = excluded.taken_at, size = excluded.size
                 WHERE taken_at <> excluded.taken_at OR size <> excluded.size",
            )?;
            for c in found {
                add.execute(params![c.path, c.kind, c.taken_at, c.size])?;
            }
            let mut removed = 0;
            let known: Vec<String> = db.captures()?.into_iter().map(|c| c.path).collect();
            for path in known {
                let under = roots.iter().any(|r| path.starts_with(&format!("{r}/")));
                if under && !found.iter().any(|c| c.path == path) {
                    db.conn
                        .execute("DELETE FROM captures WHERE path = ?1", params![path])?;
                    removed += 1;
                }
            }
            Ok(removed)
        })
    }

    /// Sets the matched game of the captures the user did not assign, in one transaction.
    pub fn set_capture_games(&self, games: &[(String, Option<i64>)]) -> Result<(), DbError> {
        self.transaction::<(), DbError>(|db| {
            let mut stmt = db.conn.prepare_cached(
                "UPDATE captures SET game_id = ?2 WHERE path = ?1 AND manual = 0",
            )?;
            for (path, game) in games {
                stmt.execute(params![path, game])?;
            }
            Ok(())
        })
    }

    /// The user puts a capture on `game_id` (or on none); a later match keeps it there.
    pub fn move_capture(&self, path: &str, game_id: Option<i64>) -> Result<bool, DbError> {
        let n = self.conn.execute(
            "UPDATE captures SET game_id = ?2, manual = 1 WHERE path = ?1",
            params![path, game_id],
        )?;
        Ok(n > 0)
    }

    /// Marks or unmarks a capture.
    pub fn set_capture_favorite(&self, path: &str, favorite: bool) -> Result<bool, DbError> {
        let n = self.conn.execute(
            "UPDATE captures SET favorite = ?2 WHERE path = ?1",
            params![path, favorite],
        )?;
        Ok(n > 0)
    }

    /// Forgets a capture (after its file was deleted).
    pub fn delete_capture(&self, path: &str) -> Result<bool, DbError> {
        let n = self
            .conn
            .execute("DELETE FROM captures WHERE path = ?1", params![path])?;
        Ok(n > 0)
    }
}
