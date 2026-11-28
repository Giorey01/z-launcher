//! Repository: what each offline metadata lookup answered for a game (`meta_lookups`), so a game
//! with no match is not looked up again at every scan.

use std::collections::HashMap;

use rusqlite::params;

use crate::db::Db;
use crate::error::DbError;

/// The answer of one lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookupRecord {
    /// Whether the source knew the game.
    pub matched: bool,
    /// When the lookup was made, Unix seconds.
    pub checked_at: i64,
}

impl Db {
    /// Records that `source` was asked about the game at `at` and did or did not know it.
    pub fn record_meta_lookup(
        &self,
        game_id: i64,
        source: &str,
        matched: bool,
        at: i64,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO meta_lookups (game_id, source, matched, checked_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(game_id, source) DO UPDATE SET
                 matched = excluded.matched, checked_at = excluded.checked_at",
            params![game_id, source, matched, at],
        )?;
        Ok(())
    }

    /// What `source` answered for each game it was asked about, by game id.
    pub fn meta_lookups(&self, source: &str) -> Result<HashMap<i64, LookupRecord>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT game_id, matched, checked_at FROM meta_lookups WHERE source = ?1")?;
        let rows = stmt.query_map(params![source], |row| {
            let record = LookupRecord {
                matched: row.get(1)?,
                checked_at: row.get(2)?,
            };
            Ok((row.get(0)?, record))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Remembers the catalogue name `name` libretro-database lists the game under.
    pub fn set_dat_name(&self, game_id: i64, name: &str) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO game_dat_names (game_id, name) VALUES (?1, ?2)
             ON CONFLICT(game_id) DO UPDATE SET name = excluded.name",
            params![game_id, name],
        )?;
        Ok(())
    }

    /// The catalogue name of every game that has one, by game id.
    pub fn dat_names(&self) -> Result<HashMap<i64, String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT game_id, name FROM game_dat_names")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
