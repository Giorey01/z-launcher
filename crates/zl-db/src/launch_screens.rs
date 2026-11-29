//! Repository: the display a game starts on, chosen for one game or for a console.
//!
//! The screen is stored as the text of the core's setting (`HERO` or `GRID`); `None` removes the
//! choice so the next level decides (the console's, then the global setting).

use rusqlite::{params, OptionalExtension};

use crate::db::Db;
use crate::error::DbError;

impl Db {
    /// The screen chosen for one game, if any.
    pub fn game_launch_screen(&self, game_id: i64) -> Result<Option<String>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT screen FROM game_launch_screen WHERE game_id = ?1",
                params![game_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Sets or, with `None`, clears the screen of one game.
    pub fn set_game_launch_screen(
        &self,
        game_id: i64,
        screen: Option<&str>,
    ) -> Result<(), DbError> {
        match screen {
            Some(s) => self.conn.execute(
                "INSERT INTO game_launch_screen (game_id, screen) VALUES (?1, ?2)
                 ON CONFLICT(game_id) DO UPDATE SET screen = excluded.screen",
                params![game_id, s],
            )?,
            None => self.conn.execute(
                "DELETE FROM game_launch_screen WHERE game_id = ?1",
                params![game_id],
            )?,
        };
        Ok(())
    }

    /// The screen chosen for a console, if any.
    pub fn platform_launch_screen(&self, platform_id: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .conn
            .query_row(
                "SELECT screen FROM platform_launch_screen WHERE platform_id = ?1",
                params![platform_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Sets or, with `None`, clears the screen of a console.
    pub fn set_platform_launch_screen(
        &self,
        platform_id: &str,
        screen: Option<&str>,
    ) -> Result<(), DbError> {
        match screen {
            Some(s) => self.conn.execute(
                "INSERT INTO platform_launch_screen (platform_id, screen) VALUES (?1, ?2)
                 ON CONFLICT(platform_id) DO UPDATE SET screen = excluded.screen",
                params![platform_id, s],
            )?,
            None => self.conn.execute(
                "DELETE FROM platform_launch_screen WHERE platform_id = ?1",
                params![platform_id],
            )?,
        };
        Ok(())
    }
}
