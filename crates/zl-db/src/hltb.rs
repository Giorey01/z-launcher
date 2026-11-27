//! Repository: the times to beat a game, from HowLongToBeat (`game_hltb`).

use rusqlite::{params, OptionalExtension};

use crate::db::Db;
use crate::error::DbError;

/// The times HowLongToBeat gives for a game, in hours.
#[derive(Debug, Clone, PartialEq)]
pub struct HltbTimes {
    /// The game.
    pub game_id: i64,
    /// The game's id on HowLongToBeat (`howlongtobeat.com/game/<id>`).
    pub hltb_id: i64,
    /// Main story.
    pub main_hours: Option<f64>,
    /// Main story plus extras.
    pub extra_hours: Option<f64>,
    /// Completionist.
    pub complete_hours: Option<f64>,
    /// When it was fetched, Unix seconds.
    pub updated_at: i64,
}

impl Db {
    /// Saves the times of a game, replacing the earlier ones.
    pub fn set_hltb(&self, times: &HltbTimes) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT INTO game_hltb
                 (game_id, hltb_id, main_hours, extra_hours, complete_hours, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(game_id) DO UPDATE SET
                 hltb_id = excluded.hltb_id, main_hours = excluded.main_hours,
                 extra_hours = excluded.extra_hours, complete_hours = excluded.complete_hours,
                 updated_at = excluded.updated_at",
            params![
                times.game_id,
                times.hltb_id,
                times.main_hours,
                times.extra_hours,
                times.complete_hours,
                times.updated_at
            ],
        )?;
        Ok(())
    }

    /// The times of a game, `None` when HowLongToBeat gave none.
    pub fn hltb_of(&self, game_id: i64) -> Result<Option<HltbTimes>, DbError> {
        let found = self
            .conn
            .query_row(
                "SELECT game_id, hltb_id, main_hours, extra_hours, complete_hours, updated_at
                 FROM game_hltb WHERE game_id = ?1",
                params![game_id],
                |row| {
                    Ok(HltbTimes {
                        game_id: row.get(0)?,
                        hltb_id: row.get(1)?,
                        main_hours: row.get(2)?,
                        extra_hours: row.get(3)?,
                        complete_hours: row.get(4)?,
                        updated_at: row.get(5)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }
}
