//! The games a metadata source did not find (RF-18): what the Metadata page lists under each
//! source, grouped by console, from the answers the sources remember (`meta_lookups`). Opening a
//! game from the list lets the user fix its title and run the source again.

use std::collections::HashMap;

use zl_config::switch as switch_cfg;
use zl_db::ScraperSource;

use crate::error::CoreError;
use crate::types::GameEntry;
use crate::Service;

/// A game a source asked about and did not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmatchedGame {
    /// The game, as the library lists it (its console, its title, its art).
    pub game: GameEntry,
    /// When the source was asked, Unix seconds.
    pub checked_at: i64,
}

impl Service {
    /// The games `source` was asked about and did not find, by console and then title. Sources
    /// that keep no answers (the user's gamelists) have none. A Switch game titledb does not
    /// know but Nintendo's own store does is found.
    pub fn unmatched_games(&self, source: ScraperSource) -> Result<Vec<UnmatchedGame>, CoreError> {
        let (rows, rescued) = {
            let db = self.db();
            let rescued = if source == ScraperSource::Switch {
                db.meta_lookups(switch_cfg::NINTENDO_EU_LOOKUP)?
            } else {
                HashMap::new()
            };
            (db.unmatched_games(source.as_str())?, rescued)
        };
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let mut games: HashMap<i64, GameEntry> =
            self.games(None)?.into_iter().map(|g| (g.id, g)).collect();
        Ok(rows
            .into_iter()
            .filter(|row| !rescued.get(&row.game_id).is_some_and(|r| r.matched))
            .filter_map(|row| {
                let game = games.remove(&row.game_id)?;
                Some(UnmatchedGame {
                    game,
                    checked_at: row.checked_at,
                })
            })
            .collect())
    }
}
