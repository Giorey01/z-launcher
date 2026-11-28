//! Repository: the snapshots of the saves vault and the folders the user chose for emulators
//! (`save_snapshots`, `save_snapshot_files`, `save_folders`; see `docs/spec/saves.md` §9).

use std::collections::{HashMap, HashSet};

use rusqlite::{params, OptionalExtension, Row};

use crate::db::Db;
use crate::error::DbError;

/// A file of a snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotFile {
    /// Path relative to the folder of the location.
    pub path: String,
    /// Size in bytes.
    pub size: i64,
    /// Lower-case hex SHA-256.
    pub sha256: String,
    /// Modification time when read, Unix milliseconds.
    pub mtime_ms: i64,
}

/// A snapshot to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSnapshot {
    /// Emulator id.
    pub emulator_id: String,
    /// Location id.
    pub location_id: String,
    /// The game, for a per-game scope.
    pub game_id: Option<i64>,
    /// The console the vault lists it under.
    pub platform_id: String,
    /// When, Unix seconds.
    pub created_at: i64,
    /// Why: `manual`, `session_end`, `before_restore` or `import`.
    pub reason: String,
    /// The user's label.
    pub label: Option<String>,
    /// Digest of the scope.
    pub digest: String,
    /// Its files.
    pub files: Vec<SnapshotFile>,
}

/// A stored snapshot, without its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotRow {
    /// Row id.
    pub id: i64,
    /// Emulator id.
    pub emulator_id: String,
    /// Location id.
    pub location_id: String,
    /// The game, for a per-game scope.
    pub game_id: Option<i64>,
    /// The console the vault lists it under.
    pub platform_id: String,
    /// When, Unix seconds.
    pub created_at: i64,
    /// Why.
    pub reason: String,
    /// The user's label.
    pub label: Option<String>,
    /// Pinned by the user.
    pub pinned: bool,
    /// Digest of the scope.
    pub digest: String,
    /// Total bytes.
    pub size: i64,
    /// Number of files.
    pub file_count: i64,
}

/// The columns of [`SnapshotRow`], in order.
const COLUMNS: &str = "id, emulator_id, location_id, game_id, platform_id, created_at, reason, \
                       label, pinned, digest, size, file_count";

/// Reads a [`SnapshotRow`] from a row of [`COLUMNS`].
fn row_of(row: &Row<'_>) -> rusqlite::Result<SnapshotRow> {
    Ok(SnapshotRow {
        id: row.get(0)?,
        emulator_id: row.get(1)?,
        location_id: row.get(2)?,
        game_id: row.get(3)?,
        platform_id: row.get(4)?,
        created_at: row.get(5)?,
        reason: row.get(6)?,
        label: row.get(7)?,
        pinned: row.get::<_, i64>(8)? != 0,
        digest: row.get(9)?,
        size: row.get(10)?,
        file_count: row.get(11)?,
    })
}

impl Db {
    /// Stores a snapshot with its files in one transaction; its id.
    pub fn add_snapshot(&mut self, snap: &NewSnapshot) -> Result<i64, DbError> {
        let tx = self.conn.transaction()?;
        let size: i64 = snap.files.iter().map(|f| f.size).sum();
        tx.execute(
            "INSERT INTO save_snapshots (emulator_id, location_id, game_id, platform_id,
                 created_at, reason, label, digest, size, file_count)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                snap.emulator_id,
                snap.location_id,
                snap.game_id,
                snap.platform_id,
                snap.created_at,
                snap.reason,
                snap.label,
                snap.digest,
                size,
                snap.files.len() as i64
            ],
        )?;
        let id = tx.last_insert_rowid();
        for f in &snap.files {
            tx.execute(
                "INSERT INTO save_snapshot_files (snapshot_id, path, size, sha256, mtime_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![id, f.path, f.size, f.sha256, f.mtime_ms],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// One snapshot, `None` when there is none with that id.
    pub fn snapshot(&self, id: i64) -> Result<Option<SnapshotRow>, DbError> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {COLUMNS} FROM save_snapshots WHERE id = ?1"),
                params![id],
                row_of,
            )
            .optional()?)
    }

    /// The files of a snapshot, in order of their paths.
    pub fn snapshot_files(&self, id: i64) -> Result<Vec<SnapshotFile>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT path, size, sha256, mtime_ms FROM save_snapshot_files
             WHERE snapshot_id = ?1 ORDER BY path",
        )?;
        let rows = stmt.query_map(params![id], |r| {
            Ok(SnapshotFile {
                path: r.get(0)?,
                size: r.get(1)?,
                sha256: r.get(2)?,
                mtime_ms: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The snapshots of a scope, newest first. A shared scope has `game_id` `None`.
    pub fn scope_snapshots(
        &self,
        emulator_id: &str,
        location_id: &str,
        game_id: Option<i64>,
    ) -> Result<Vec<SnapshotRow>, DbError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM save_snapshots
             WHERE emulator_id = ?1 AND location_id = ?2 AND game_id IS ?3
             ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map(params![emulator_id, location_id, game_id], row_of)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every snapshot, newest first (the vault groups them by console).
    pub fn all_snapshots(&self) -> Result<Vec<SnapshotRow>, DbError> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM save_snapshots ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = stmt.query_map([], row_of)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Pins or unpins a snapshot.
    pub fn set_snapshot_pinned(&self, id: i64, pinned: bool) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE save_snapshots SET pinned = ?2 WHERE id = ?1",
            params![id, pinned],
        )?;
        Ok(())
    }

    /// Sets the label of a snapshot (`None` clears it).
    pub fn set_snapshot_label(&self, id: i64, label: Option<&str>) -> Result<(), DbError> {
        self.conn.execute(
            "UPDATE save_snapshots SET label = ?2 WHERE id = ?1",
            params![id, label],
        )?;
        Ok(())
    }

    /// Deletes snapshots with their files.
    pub fn delete_snapshots(&self, ids: &[i64]) -> Result<(), DbError> {
        for id in ids {
            self.conn
                .execute("DELETE FROM save_snapshots WHERE id = ?1", params![id])?;
        }
        Ok(())
    }

    /// The SHA-256 of every file any snapshot uses (what the blob store must keep).
    pub fn referenced_blobs(&self) -> Result<HashSet<String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT sha256 FROM save_snapshot_files")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Sets the folder the user chose for an emulator (`None` removes it).
    pub fn set_save_folder(&self, emulator_id: &str, path: Option<&str>) -> Result<(), DbError> {
        match path {
            Some(path) => self.conn.execute(
                "INSERT INTO save_folders (emulator_id, path) VALUES (?1, ?2)
                 ON CONFLICT(emulator_id) DO UPDATE SET path = excluded.path",
                params![emulator_id, path],
            )?,
            None => self.conn.execute(
                "DELETE FROM save_folders WHERE emulator_id = ?1",
                params![emulator_id],
            )?,
        };
        Ok(())
    }

    /// The folders the user chose, by emulator id.
    pub fn save_folders(&self) -> Result<HashMap<String, String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT emulator_id, path FROM save_folders")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
