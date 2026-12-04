//! The games that have saves (RF-60, `docs/spec/saves.md` §10): the cards of the Saves Pod. A
//! game is listed when it has files of its own or versions, or when it was played and its saves
//! can only be in a shared container of its console or behind an emulator out of reach.

use std::collections::HashMap;

use zl_db::{PlayStats, SnapshotRow};
use zl_saves::{presence, GameKey, GamePresence};

use crate::error::CoreError;
use crate::saves_types::{SaveCard, SaveLibrary};
use crate::types::GameEntry;
use crate::Service;

/// Milliseconds in a second.
const MILLIS: i64 = 1000;

/// What the versions say, by game and by console for the shared containers.
#[derive(Default)]
struct Versions {
    /// Count and newest moment of the versions of each game.
    by_game: HashMap<i64, (u32, i64)>,
    /// Count and newest moment of the versions of the shared scopes of each console.
    by_console: HashMap<String, (u32, i64)>,
}

impl Versions {
    /// Tallies the snapshots.
    fn of(rows: &[SnapshotRow]) -> Versions {
        let mut out = Versions::default();
        for row in rows {
            let slot = match row.game_id {
                Some(id) => out.by_game.entry(id).or_default(),
                None => out.by_console.entry(row.platform_id.clone()).or_default(),
            };
            slot.0 += 1;
            slot.1 = slot.1.max(row.created_at);
        }
        out
    }
}

/// The card of a game, when it belongs in the grid.
fn card_of(
    game: GameEntry,
    found: &GamePresence,
    versions: &Versions,
    played: &PlayStats,
) -> Option<SaveCard> {
    let own = versions.by_game.get(&game.id).copied().unwrap_or_default();
    // The versions of a shared container count for a game that may save in it: not for one whose
    // own files were found where the container is (`presence`).
    let shared = if found.shared || found.own_mtime_ms.is_none() {
        versions
            .by_console
            .get(&game.platform_id)
            .copied()
            .unwrap_or_default()
    } else {
        (0, 0)
    };
    let was_played = played.last_played > 0;
    let behind = found.shared || found.blocked.is_some() || shared.0 > 0;
    if own.0 == 0 && found.own_mtime_ms.is_none() && !(was_played && behind) {
        return None;
    }
    let file_at = found.own_mtime_ms.unwrap_or(0) / MILLIS;
    Some(SaveCard {
        versions: own.0 + shared.0,
        last_at: own.1.max(shared.1).max(file_at).max(played.last_played),
        own: found.own_mtime_ms.is_some(),
        shared: found.shared || shared.0 > 0,
        blocked: found.blocked.map(|r| r.code().to_string()),
        game,
    })
}

impl Service {
    /// The games that have saves, the latest activity first, and the emulators of `packages`.
    pub fn save_library(&self, packages: &[String]) -> Result<SaveLibrary, CoreError> {
        let games = self.listed_games(None)?;
        let keys = self.game_keys(&games)?;
        let setup = self.save_env(packages)?;
        let env = setup.env(&self.saves.found);
        let _busy = self.saves_busy();
        let got = presence(&self.platforms, self.save_access().as_ref(), &env, &keys);
        let (versions, played) = {
            let db = self.db();
            (Versions::of(&db.all_snapshots()?), db.all_play_stats()?)
        };
        let mut cards: Vec<SaveCard> = games
            .into_iter()
            .zip(&got.games)
            .filter_map(|(game, found)| {
                let stats = played.get(&game.id).copied().unwrap_or_default();
                card_of(game, found, &versions, &stats)
            })
            .collect();
        cards.sort_by_key(|c| std::cmp::Reverse(c.last_at));
        Ok(SaveLibrary {
            emulators: got
                .reports
                .into_iter()
                .map(|r| self.emulator_view(r))
                .collect(),
            games: cards,
        })
    }

    /// The values each of `games` gives to the variables of a location, in the same order.
    fn game_keys(&self, games: &[GameEntry]) -> Result<Vec<GameKey>, CoreError> {
        let db = self.db();
        games
            .iter()
            .map(|g| {
                let row = db.game(g.id)?.ok_or(CoreError::NotFound)?;
                Ok(self.game_key(&row))
            })
            .collect()
    }
}
