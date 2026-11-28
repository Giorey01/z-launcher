//! Repository: what is known about the achievements of each game (`achievement_games`,
//! `achievement_cache`, `ra_game_lists`).

use rusqlite::{params, OptionalExtension};

use crate::db::Db;
use crate::error::DbError;

/// The RetroAchievements side of a game: the hash of its main file and the game it matched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AchievementGame {
    /// The game.
    pub game_id: i64,
    /// RetroAchievements console it was hashed as.
    pub console_id: i64,
    /// The hash, `None` when the file could not be hashed.
    pub ra_hash: Option<String>,
    /// Why it could not be hashed (a stable code), `None` when it could.
    pub hash_error: Option<String>,
    /// The file that was hashed.
    pub file_path: Option<String>,
    /// Its size when it was hashed.
    pub file_size: Option<i64>,
    /// Its modification time when it was hashed, Unix milliseconds.
    pub file_mtime: Option<i64>,
    /// The game of the site it matched.
    pub ra_game_id: Option<i64>,
    /// How it matched: `hash` or `manual`.
    pub match_source: Option<String>,
    /// When the site was last asked about it, Unix seconds.
    pub checked_at: i64,
}

/// The last reading of the achievements of a game from one service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedAchievements {
    /// When it was read, Unix seconds.
    pub fetched_at: i64,
    /// Achievements in the set.
    pub total: u32,
    /// Achievements the user had.
    pub unlocked: u32,
    /// The set as JSON.
    pub body: String,
}

/// Columns of [`AchievementGame`] in the order the queries read them.
const GAME_COLUMNS: &str = "game_id, console_id, ra_hash, hash_error, file_path, file_size, \
    file_mtime, ra_game_id, match_source, checked_at";

impl Db {
    /// What is stored for `game_id`, if anything.
    pub fn achievement_game(&self, game_id: i64) -> Result<Option<AchievementGame>, DbError> {
        let sql = format!("SELECT {GAME_COLUMNS} FROM achievement_games WHERE game_id = ?1");
        Ok(self
            .conn
            .query_row(&sql, params![game_id], |row| {
                Ok(AchievementGame {
                    game_id: row.get(0)?,
                    console_id: row.get(1)?,
                    ra_hash: row.get(2)?,
                    hash_error: row.get(3)?,
                    file_path: row.get(4)?,
                    file_size: row.get(5)?,
                    file_mtime: row.get(6)?,
                    ra_game_id: row.get(7)?,
                    match_source: row.get(8)?,
                    checked_at: row.get(9)?,
                })
            })
            .optional()?)
    }

    /// Stores `row`, replacing what was there for its game.
    pub fn save_achievement_game(&self, row: &AchievementGame) -> Result<(), DbError> {
        self.conn.execute(
            &format!(
                "INSERT OR REPLACE INTO achievement_games ({GAME_COLUMNS})
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)"
            ),
            params![
                row.game_id,
                row.console_id,
                row.ra_hash,
                row.hash_error,
                row.file_path,
                row.file_size,
                row.file_mtime,
                row.ra_game_id,
                row.match_source,
                row.checked_at
            ],
        )?;
        Ok(())
    }

    /// Forgets what is stored for `game_id`: the hash, the match and the cached readings.
    pub fn forget_achievements(&self, game_id: i64) -> Result<(), DbError> {
        self.conn.execute(
            "DELETE FROM achievement_games WHERE game_id = ?1",
            params![game_id],
        )?;
        self.conn.execute(
            "DELETE FROM achievement_cache WHERE game_id = ?1",
            params![game_id],
        )?;
        Ok(())
    }

    /// The last reading of `source` (`ra` or `steam`) for a game.
    pub fn cached_achievements(
        &self,
        game_id: i64,
        source: &str,
    ) -> Result<Option<CachedAchievements>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT fetched_at, total, unlocked, body FROM achievement_cache
                 WHERE game_id = ?1 AND source = ?2",
                params![game_id, source],
                |row| {
                    Ok(CachedAchievements {
                        fetched_at: row.get(0)?,
                        total: row.get(1)?,
                        unlocked: row.get(2)?,
                        body: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    /// Stores a reading of `source` for a game, replacing the earlier one.
    pub fn save_cached_achievements(
        &self,
        game_id: i64,
        source: &str,
        reading: &CachedAchievements,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO achievement_cache (game_id, source, fetched_at, total, unlocked, body)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                game_id,
                source,
                reading.fetched_at,
                reading.total,
                reading.unlocked,
                reading.body
            ],
        )?;
        Ok(())
    }

    /// The unlocked and total counts of the latest reading of a game, from any service.
    pub fn achievement_counts(&self, game_id: i64) -> Result<Option<(u32, u32)>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT unlocked, total FROM achievement_cache WHERE game_id = ?1
                 ORDER BY fetched_at DESC LIMIT 1",
                params![game_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    /// The game list of a console as `(fetched_at, JSON)`.
    pub fn ra_game_list(&self, console_id: i64) -> Result<Option<(i64, String)>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT fetched_at, body FROM ra_game_lists WHERE console_id = ?1",
                params![console_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?)
    }

    /// Stores the game list of a console, replacing the earlier one.
    pub fn save_ra_game_list(
        &self,
        console_id: i64,
        fetched_at: i64,
        body: &str,
    ) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO ra_game_lists (console_id, fetched_at, body) VALUES (?1, ?2, ?3)",
            params![console_id, fetched_at, body],
        )?;
        Ok(())
    }
}
