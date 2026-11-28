//! Repository: which source wrote each text field of a game (`meta_field_sources`), and the games
//! a source did not know (read from `meta_lookups`), for the lists on the Metadata page.

use std::collections::HashMap;

use rusqlite::params;

use crate::db::Db;
use crate::error::DbError;

/// A game a source asked about and did not know, with what is needed to list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedGame {
    /// The game.
    pub game_id: i64,
    /// Canonical id of its platform.
    pub platform_id: String,
    /// Its title in the library.
    pub title: String,
    /// When the source was asked, Unix seconds.
    pub checked_at: i64,
}

impl Db {
    /// Records that `source` wrote `field` (its stored spelling) of a game at `at`.
    pub fn record_field_source(
        &self,
        game_id: i64,
        field: &str,
        source: &str,
        at: i64,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO meta_field_sources (game_id, field, source, written_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(game_id, field) DO UPDATE SET
                 source = excluded.source, written_at = excluded.written_at",
            params![game_id, field, source, at],
        )?;
        Ok(())
    }

    /// The source that wrote each text field of a game, by field spelling.
    pub fn field_sources(&self, game_id: i64) -> Result<HashMap<String, String>, DbError> {
        let mut stmt = self
            .conn
            .prepare("SELECT field, source FROM meta_field_sources WHERE game_id = ?1")?;
        let rows = stmt.query_map(params![game_id], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The games `source` was asked about and did not know, by platform then title.
    pub fn unmatched_games(&self, source: &str) -> Result<Vec<UnmatchedGame>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT g.id, g.platform_id, g.title, l.checked_at
             FROM meta_lookups l JOIN games g ON g.id = l.game_id
             WHERE l.source = ?1 AND l.matched = 0 AND g.missing = 0
             ORDER BY g.platform_id, g.title COLLATE NOCASE, g.id",
        )?;
        let rows = stmt.query_map(params![source], |row| {
            Ok(UnmatchedGame {
                game_id: row.get(0)?,
                platform_id: row.get(1)?,
                title: row.get(2)?,
                checked_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
