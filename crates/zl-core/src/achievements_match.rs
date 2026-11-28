//! Matching a game with RetroAchievements (RF-53, RF-54): hashing its main file, asking the site
//! for the game of the hash, matching by hand when the site does not know it, and the check
//! of what a session unlocked (RF-55).
//!
//! The hash is kept per game and is current while the file's size and modification time are
//! unchanged, so a ROM is read once. A hash the site did not know is asked again only after
//! `RA_UNMATCHED_RETRY_SECS`. A match chosen by hand is never replaced by a hash.

use std::path::{Path, PathBuf};

use zl_achievements::{
    console_of, hash_rom_in, search, AchievementSet, RaClient, RaGameHit, Source,
};
use zl_config::achievements as cfg;
use zl_db::{AchievementGame, Game};
use zl_net::HttpClient;

use crate::achievements::{ra_problem, AchievementsProblem, AchievementsView, NewUnlock};
use crate::error::CoreError;
use crate::libretro::now_secs;
use crate::Service;

/// How a match was made: by the hash.
const BY_HASH: &str = "hash";
/// How a match was made: chosen by the user.
const BY_HAND: &str = "manual";

/// Any storage failure while matching is shown as the service being out of reach.
fn offline<E>(_: E) -> AchievementsProblem {
    AchievementsProblem::Offline
}

/// A row with nothing known but the game and its console.
fn blank_row(game_id: i64, console: u32) -> AchievementGame {
    AchievementGame {
        game_id,
        console_id: i64::from(console),
        ra_hash: None,
        hash_error: None,
        file_path: None,
        file_size: None,
        file_mtime: None,
        ra_game_id: None,
        match_source: None,
        checked_at: 0,
    }
}

/// The size and modification time (Unix milliseconds) of a file.
fn stamp(path: &Path) -> Option<(i64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    let size = i64::try_from(meta.len()).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    Some((size, i64::try_from(mtime.as_millis()).ok()?))
}

impl Service {
    /// The file of a game that is hashed: its path when that is a file, else its first file.
    fn main_file(&self, game: &Game) -> Result<Option<PathBuf>, CoreError> {
        let own = PathBuf::from(&game.path);
        if own.is_file() {
            return Ok(Some(own));
        }
        let files = self.db().game_files(game.id)?;
        Ok(files
            .into_iter()
            .map(|f| PathBuf::from(f.path))
            .find(|p| p.is_file()))
    }

    /// The RetroAchievements reading of a game: hash, match, then the site's progress.
    pub(crate) fn ra_achievements(
        &self,
        game: &Game,
        http: &dyn HttpClient,
        force: bool,
    ) -> Result<AchievementsView, CoreError> {
        let Some((user, key)) = self.ra_credentials()? else {
            return Ok(AchievementsView::problem(AchievementsProblem::NoAccount));
        };
        let Some(console) = console_of(&game.platform_id) else {
            return Ok(AchievementsView::problem(AchievementsProblem::Unsupported));
        };
        let ra = RaClient::new(http, &user, &key);
        let row = match self.matched_row(game, console, &ra) {
            Ok(row) => row,
            Err(problem) => return Ok(AchievementsView::problem(problem)),
        };
        let Some(ra_game) = row.ra_game_id else {
            let problem = if row.ra_hash.is_some() {
                AchievementsProblem::NotMatched
            } else {
                AchievementsProblem::HashFailed
            };
            return Ok(AchievementsView::problem(problem));
        };
        if let Some(set) = self.fresh_reading(game.id, Source::Ra, force)? {
            let by = row.match_source.clone();
            return Ok(AchievementsView {
                set: Some(set),
                problem: None,
                matched_by: by,
            });
        }
        let fresh = ra.game_progress(ra_game).map_err(|e| ra_problem(&e));
        self.view_of(game.id, Source::Ra, fresh, row.match_source)
    }

    /// The stored row of a game brought up to date: hashed when the file is new or changed, the
    /// site asked about the hash when no match is known (a match by hand is left alone).
    fn matched_row(
        &self,
        game: &Game,
        console: u32,
        ra: &RaClient<'_>,
    ) -> Result<AchievementGame, AchievementsProblem> {
        let stored = self.db().achievement_game(game.id).map_err(offline)?;
        let mut row = self.hashed_row(game, console, stored).map_err(offline)?;
        let due = now_secs() - row.checked_at >= cfg::RA_UNMATCHED_RETRY_SECS;
        let asks = row.ra_game_id.is_none() && row.ra_hash.is_some() && due;
        if asks {
            let hash = row.ra_hash.clone().unwrap_or_default();
            row.ra_game_id = ra.game_id_for_hash(&hash).map_err(|e| ra_problem(&e))?;
            row.match_source = row.ra_game_id.map(|_| BY_HASH.to_string());
            row.checked_at = now_secs();
            self.db().save_achievement_game(&row).map_err(offline)?;
        }
        Ok(row)
    }

    /// The row of a game with the hash of its main file current: the stored one when the file
    /// did not change, otherwise a new one (the match by hand is kept).
    fn hashed_row(
        &self,
        game: &Game,
        console: u32,
        stored: Option<AchievementGame>,
    ) -> Result<AchievementGame, CoreError> {
        let file = self.main_file(game)?;
        let stamped = file.as_deref().and_then(stamp);
        if let (Some(row), Some((size, mtime))) = (&stored, stamped) {
            let same = row.file_size == Some(size) && row.file_mtime == Some(mtime);
            if same && row.console_id == i64::from(console) {
                return Ok(row.clone());
            }
        }
        let by_hand = stored
            .as_ref()
            .filter(|r| r.match_source.as_deref() == Some(BY_HAND));
        let (hash, error) = match &file {
            Some(path) => {
                match hash_rom_in(console, path, &self.data_dir.join(cfg::DISC_SCRATCH_FOLDER)) {
                    Ok(hash) => (Some(hash), None),
                    Err(failure) => (None, Some(failure.code().to_string())),
                }
            }
            None => (None, Some("unreadable".to_string())),
        };
        let row = AchievementGame {
            ra_hash: hash,
            hash_error: error,
            file_path: file.map(|p| p.to_string_lossy().into_owned()),
            file_size: stamped.map(|s| s.0),
            file_mtime: stamped.map(|s| s.1),
            ra_game_id: by_hand.and_then(|r| r.ra_game_id),
            match_source: by_hand.map(|_| BY_HAND.to_string()),
            ..blank_row(game.id, console)
        };
        self.db().save_achievement_game(&row)?;
        Ok(row)
    }

    /// The games of the RetroAchievements list of the console of a game that match `query`, for
    /// matching by hand. The list is cached for `RA_GAME_LIST_TTL_SECS`.
    pub fn ra_search(
        &self,
        game_id: i64,
        query: &str,
        http: &dyn HttpClient,
    ) -> Result<Vec<RaGameHit>, CoreError> {
        let game = self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        let console = console_of(&game.platform_id).ok_or(CoreError::InvalidInput)?;
        let (user, key) = self.ra_credentials()?.ok_or(CoreError::InvalidInput)?;
        let list = self.ra_game_list(console, &RaClient::new(http, &user, &key))?;
        Ok(search(&list, query, cfg::RA_SEARCH_LIMIT))
    }

    /// The game list of a console, from the cache or from the site.
    fn ra_game_list(&self, console: u32, ra: &RaClient<'_>) -> Result<Vec<RaGameHit>, CoreError> {
        let cached = self.db().ra_game_list(i64::from(console))?;
        let fresh = cached.filter(|(at, _)| now_secs() - at < cfg::RA_GAME_LIST_TTL_SECS);
        if let Some(list) = fresh.and_then(|(_, body)| serde_json::from_str(&body).ok()) {
            return Ok(list);
        }
        let list = ra.game_list(console).map_err(|_| CoreError::Io)?;
        let body = serde_json::to_string(&list).map_err(|_| CoreError::Io)?;
        self.db()
            .save_ra_game_list(i64::from(console), now_secs(), &body)?;
        Ok(list)
    }

    /// Matches a game with the RetroAchievements game `ra_game_id` by hand, or with `None` drops
    /// the match and the readings so the hash decides again.
    pub fn ra_match(&self, game_id: i64, ra_game_id: Option<i64>) -> Result<(), CoreError> {
        let game = self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        let console = console_of(&game.platform_id).ok_or(CoreError::InvalidInput)?;
        let stored = self.db().achievement_game(game_id)?;
        self.db().forget_achievements(game_id)?;
        let Some(id) = ra_game_id else {
            return Ok(());
        };
        let row = AchievementGame {
            game_id,
            console_id: i64::from(console),
            ra_game_id: Some(id),
            match_source: Some(BY_HAND.to_string()),
            checked_at: now_secs(),
            ..stored.unwrap_or_else(|| blank_row(game_id, console))
        };
        Ok(self.db().save_achievement_game(&row)?)
    }

    /// Reads the achievements of a game again after a session and returns what the user won
    /// since the previous reading. A game never read before only gets its first reading, so
    /// nothing old is announced as new.
    pub fn achievements_after_session(
        &self,
        game_id: i64,
        http: &dyn HttpClient,
        language: &str,
    ) -> Result<Vec<NewUnlock>, CoreError> {
        let before = [Source::Ra, Source::Steam]
            .into_iter()
            .find_map(|s| self.last_reading(game_id, s).ok().flatten());
        let view = self.achievements(game_id, http, language, true)?;
        let (Some(before), Some(after)) = (before, view.set) else {
            return Ok(Vec::new());
        };
        if before.source != after.source || view.problem.is_some() {
            return Ok(Vec::new());
        }
        Ok(unlocks(&after, &before))
    }
}

/// What `after` unlocked that `before` had not.
fn unlocks(after: &AchievementSet, before: &AchievementSet) -> Vec<NewUnlock> {
    after
        .newly_unlocked(before)
        .into_iter()
        .map(|a| NewUnlock {
            title: a.title.clone(),
            points: a.points,
        })
        .collect()
}
