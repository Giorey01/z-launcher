//! The play of one day across all games: what the Log overlay shows (`docs/spec/overlay.md`).

use zl_config::overlay as cfg;
use zl_sessions::day_start;

use crate::error::CoreError;
use crate::Service;

/// One session of the day with the title of its game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodaySession {
    /// The game.
    pub game_id: i64,
    /// Title of the game as the launcher shows it.
    pub title: String,
    /// Start, Unix seconds.
    pub started_at: i64,
    /// Seconds played.
    pub seconds: i64,
}

/// The play of the current day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodayPlay {
    /// Seconds played in all the sessions of the day.
    pub total_seconds: i64,
    /// The latest sessions, newest first, at most [`cfg::TODAY_SESSION_LIMIT`].
    pub sessions: Vec<TodaySession>,
}

impl Service {
    /// The play of the day `now` (Unix seconds) falls in, for a time zone `utc_offset` seconds east
    /// of UTC. A session counts in the day it started.
    pub fn today_play(&self, now: i64, utc_offset: i64) -> Result<TodayPlay, CoreError> {
        let rows = self.db().sessions_since(day_start(now, utc_offset))?;
        let total_seconds = rows.iter().map(|s| s.seconds).sum();
        let mut sessions = Vec::new();
        for row in rows.into_iter().take(cfg::TODAY_SESSION_LIMIT) {
            let title = self.game_details(row.game_id)?.display_title;
            sessions.push(TodaySession {
                game_id: row.game_id,
                title,
                started_at: row.started_at,
                seconds: row.seconds,
            });
        }
        Ok(TodayPlay {
            total_seconds,
            sessions,
        })
    }
}
