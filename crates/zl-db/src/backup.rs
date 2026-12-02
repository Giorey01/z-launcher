//! Repository for backups (RF-71): a consistent copy of the database, the blanking of secret
//! rows in that copy, the rewrite of stored paths when the storage differs, and the removal of
//! the saves vault rows when the vault files are not restored. Every statement of the feature
//! lives here; `zl-backup` only decides which paths and rows.

use std::path::Path;
use std::sync::Arc;

use rusqlite::functions::FunctionFlags;
use rusqlite::{params_from_iter, Connection};

use crate::db::Db;
use crate::error::DbError;

/// Maps a stored path to its new spelling; `None` leaves the path as it is.
pub type PathMapper = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Columns that hold a file system path, as `(table, column)`. Each is rewritten in one
/// statement; the SAF tree URIs of `rom_roots.saf_tree` are not paths and are left alone.
const PATH_COLUMNS: [(&str, &str); 7] = [
    ("rom_roots", "path"),
    ("games", "path"),
    ("game_files", "path"),
    ("game_media", "path"),
    ("rom_hashes", "file_path"),
    ("achievement_games", "file_path"),
    ("save_folders", "path"),
];

/// Name of the SQL function that applies the [`PathMapper`] inside a statement.
const MAP_FUNCTION: &str = "zl_map_path";

/// Empties the performance recordings of a copy and shrinks the file, so the series stay out of
/// the backup (`docs/spec/perf.md` §9). The games recorded every time (`perf_games`) are a
/// preference and stay.
fn drop_perf_runs(copy: &Connection) -> Result<(), DbError> {
    let removed = copy.execute("DELETE FROM perf_runs", [])?;
    if removed > 0 {
        copy.execute_batch("VACUUM")?;
    }
    Ok(())
}

impl Db {
    /// Writes a consistent copy of the database to `dest` (which must not exist): `VACUUM INTO`
    /// reads one snapshot of the file, so a write by another connection never tears it. The
    /// copy is left in rollback-journal mode (one file), the settings rows named in
    /// `blank_settings` are emptied in it and the performance recordings are dropped from it;
    /// the live database is not touched.
    pub fn copy_to(&self, dest: &Path, blank_settings: &[&str]) -> Result<(), DbError> {
        let target = dest.to_string_lossy();
        self.conn.execute("VACUUM INTO ?1", [target.as_ref()])?;
        let copy = Connection::open(dest)?;
        copy.pragma_update(None, "journal_mode", "DELETE")?;
        if !blank_settings.is_empty() {
            let marks = vec!["?"; blank_settings.len()].join(",");
            copy.execute(
                &format!("UPDATE settings SET value = '' WHERE key IN ({marks})"),
                params_from_iter(blank_settings.iter()),
            )?;
        }
        drop_perf_runs(&copy)?;
        Ok(())
    }

    /// Rewrites every stored path (and the settings in `path_settings`) through `map`, in one
    /// transaction. Returns how many values changed.
    pub fn remap_paths(&self, map: PathMapper, path_settings: &[&str]) -> Result<u64, DbError> {
        self.conn.create_scalar_function(
            MAP_FUNCTION,
            1,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
            move |ctx| {
                let path: String = ctx.get(0)?;
                Ok(map(&path).unwrap_or(path))
            },
        )?;
        let changed = self.transaction::<u64, DbError>(|db| {
            let mut total = 0u64;
            for (table, column) in PATH_COLUMNS {
                total += db.remap_column(table, column, "1=1", &[])?;
            }
            for key in path_settings {
                total += db.remap_column("settings", "value", "key = ?1", &[*key])?;
            }
            Ok(total)
        });
        self.conn.remove_function(MAP_FUNCTION, 1)?;
        changed
    }

    /// Rewrites one column through the SQL function, for the rows matching `filter`.
    fn remap_column(
        &self,
        table: &str,
        column: &str,
        filter: &str,
        args: &[&str],
    ) -> Result<u64, DbError> {
        let sql = format!(
            "UPDATE {table} SET {column} = {MAP_FUNCTION}({column})
             WHERE {filter} AND {column} <> {MAP_FUNCTION}({column})"
        );
        let changed = self.conn.execute(&sql, params_from_iter(args.iter()))?;
        Ok(changed as u64)
    }

    /// Deletes every version of the saves vault (the files go with the cascade). Used when a
    /// backup restores the database without the vault's files, so no row points at a missing blob.
    pub fn clear_save_snapshots(&self) -> Result<u64, DbError> {
        Ok(self.conn.execute("DELETE FROM save_snapshots", [])? as u64)
    }
}
