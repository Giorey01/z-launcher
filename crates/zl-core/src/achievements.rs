//! Achievements of a game (RF-32, RF-54, RF-55, RF-56): the RetroAchievements account, the
//! reading of a game's achievements from RetroAchievements or from Steam, a short count for the
//! badge, and the check after a session.
//!
//! A Steam game (it has a `steamappid` tag) reads Steam with the user's Web API key; any other
//! game reads RetroAchievements: its main file is hashed (see [`crate::achievements_match`]),
//! the hash gives the game of the site, and the user's name and key give the progress. Every
//! reading is cached in the database, so the tab draws without the network and stays gentle:
//! the site is asked again only when the cache is older than `ACHIEVEMENTS_TTL_SECS`, or when
//! the app asks after a session. The network is never used while the database is locked.

use zl_achievements::{
    AchievementSet, RaClient, RaError, Source, SteamAchError, SteamAchievements,
};
use zl_config::achievements as cfg;
use zl_db::CachedAchievements;
use zl_net::HttpClient;
use zl_steam::SteamWeb;

use crate::error::CoreError;
use crate::libretro::now_secs;
use crate::secrets::SECRET_RA_KEY;
use crate::steam_library::SteamProblem;
use crate::Service;

/// Settings key of the user's RetroAchievements name.
pub(crate) const KEY_RA_USER: &str = "achievements.ra_user";
/// Tag of a Steam game's tag file. A format fact.
const STEAM_TAG: &str = "steamappid";

/// What is configured for RetroAchievements (the key itself never leaves the core).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaAccount {
    /// Whether a key is stored.
    pub has_key: bool,
    /// The user's name on the site.
    pub user: Option<String>,
}

/// Why the achievements of a game could not be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchievementsProblem {
    /// No RetroAchievements name or key (or no Steam key) is set.
    NoAccount,
    /// The service refused the key.
    KeyRefused,
    /// The platform has no RetroAchievements console.
    Unsupported,
    /// The game's file could not be hashed.
    HashFailed,
    /// The site does not know the game's hash: it can be matched by hand.
    NotMatched,
    /// The Steam profile hides its game details.
    PrivateProfile,
    /// The game has no achievements.
    NoAchievements,
    /// The service could not be reached (a cached reading, if any, is shown).
    Offline,
}

/// The achievements of a game as the tab draws them.
#[derive(Debug, Clone, PartialEq)]
pub struct AchievementsView {
    /// The set, from the service or from the cache.
    pub set: Option<AchievementSet>,
    /// Why there is no set, or why it may be out of date.
    pub problem: Option<AchievementsProblem>,
    /// How the game was matched with RetroAchievements: `hash` or `manual`.
    pub matched_by: Option<String>,
}

impl AchievementsView {
    /// A view with only a problem.
    pub(crate) fn problem(problem: AchievementsProblem) -> Self {
        Self {
            set: None,
            problem: Some(problem),
            matched_by: None,
        }
    }
}

/// An achievement the user won since the last reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUnlock {
    /// Its title.
    pub title: String,
    /// Points it gives.
    pub points: u32,
}

/// The problem a RetroAchievements error stands for.
pub(crate) fn ra_problem(e: &RaError) -> AchievementsProblem {
    match e {
        RaError::KeyRefused => AchievementsProblem::KeyRefused,
        RaError::Network(_) | RaError::Parse(_) => AchievementsProblem::Offline,
    }
}

/// The problem a Steam error stands for.
fn steam_problem(e: &SteamAchError) -> AchievementsProblem {
    match e {
        SteamAchError::KeyRefused => AchievementsProblem::KeyRefused,
        SteamAchError::PrivateProfile => AchievementsProblem::PrivateProfile,
        SteamAchError::NoAchievements => AchievementsProblem::NoAchievements,
        SteamAchError::Network(_) | SteamAchError::Parse(_) => AchievementsProblem::Offline,
    }
}

impl Service {
    /// The stored RetroAchievements account (without the key).
    pub fn ra_account(&self) -> Result<RaAccount, CoreError> {
        Ok(RaAccount {
            has_key: self.secret(SECRET_RA_KEY).is_some(),
            user: self.db().setting(KEY_RA_USER)?.filter(|u| !u.is_empty()),
        })
    }

    /// Stores the name and the Web API key (`None` keeps a value, blank removes it).
    /// `InvalidInput` for a name or a key with spaces or control characters.
    pub fn set_ra_account(&self, user: Option<&str>, key: Option<&str>) -> Result<(), CoreError> {
        let plain = |t: &str| t.chars().all(|c| c.is_ascii_graphic());
        let (user, key) = (user.map(str::trim), key.map(str::trim));
        if user.is_some_and(|u| !plain(u)) || key.is_some_and(|k| !plain(k)) {
            return Err(CoreError::InvalidInput);
        }
        if let Some(k) = key {
            self.set_secret(SECRET_RA_KEY, Some(k).filter(|k| !k.is_empty()))?;
        }
        if let Some(u) = user {
            self.db().set_setting(KEY_RA_USER, u)?;
        }
        Ok(())
    }

    /// Checks the stored name and key against the site: `None` when they work.
    pub fn check_ra_account(
        &self,
        http: &dyn HttpClient,
    ) -> Result<Option<AchievementsProblem>, CoreError> {
        let Some((user, key)) = self.ra_credentials()? else {
            return Ok(Some(AchievementsProblem::NoAccount));
        };
        Ok(RaClient::new(http, &user, &key)
            .check()
            .err()
            .map(|e| ra_problem(&e)))
    }

    /// The stored name and key, when both are set.
    pub(crate) fn ra_credentials(&self) -> Result<Option<(String, String)>, CoreError> {
        let user = self.db().setting(KEY_RA_USER)?.filter(|u| !u.is_empty());
        Ok(user.zip(self.secret(SECRET_RA_KEY)))
    }

    /// The count for the badge of a game ("12/40"), from the last reading; `None` when the
    /// achievements were never read. It never uses the network.
    pub fn achievements_badge(&self, game_id: i64) -> Result<Option<String>, CoreError> {
        let counts = self.db().achievement_counts(game_id)?;
        Ok(counts
            .filter(|(_, total)| *total > 0)
            .map(|(unlocked, total)| format!("{unlocked}/{total}")))
    }

    /// The achievements of a game. The cache answers while it is fresh, unless `force`; when the
    /// service cannot be reached the cached reading comes back with `Offline`. `language` is the
    /// Steam name of the app's language (`english`, `italian`).
    pub fn achievements(
        &self,
        game_id: i64,
        http: &dyn HttpClient,
        language: &str,
        force: bool,
    ) -> Result<AchievementsView, CoreError> {
        let game = self.db().game(game_id)?.ok_or(CoreError::NotFound)?;
        let tags = self.db().game_tags(game_id)?;
        let app_id = tags
            .iter()
            .find(|(k, _)| k == STEAM_TAG)
            .and_then(|(_, v)| v.trim().parse::<u32>().ok());
        match app_id {
            Some(app) => self.steam_achievements(game_id, app, http, language, force),
            None => self.ra_achievements(&game, http, force),
        }
    }

    /// The reading of the cache of `source` when it is fresh enough to use.
    pub(crate) fn fresh_reading(
        &self,
        game_id: i64,
        source: Source,
        force: bool,
    ) -> Result<Option<AchievementSet>, CoreError> {
        let cached = self.db().cached_achievements(game_id, source.as_str())?;
        let fresh =
            cached.filter(|c| !force && now_secs() - c.fetched_at < cfg::ACHIEVEMENTS_TTL_SECS);
        Ok(fresh.and_then(|c| serde_json::from_str(&c.body).ok()))
    }

    /// The last reading of `source` whatever its age.
    pub(crate) fn last_reading(
        &self,
        game_id: i64,
        source: Source,
    ) -> Result<Option<AchievementSet>, CoreError> {
        let cached = self.db().cached_achievements(game_id, source.as_str())?;
        Ok(cached.and_then(|c| serde_json::from_str(&c.body).ok()))
    }

    /// Stores `set` as the latest reading of a game.
    pub(crate) fn keep_reading(&self, game_id: i64, set: &AchievementSet) -> Result<(), CoreError> {
        let body = serde_json::to_string(set).map_err(|_| CoreError::Io)?;
        let reading = CachedAchievements {
            fetched_at: now_secs(),
            total: set.total(),
            unlocked: set.unlocked(),
            body,
        };
        Ok(self
            .db()
            .save_cached_achievements(game_id, set.source.as_str(), &reading)?)
    }

    /// The view after a service answered `fresh`: the new set, or the old one marked offline.
    pub(crate) fn view_of(
        &self,
        game_id: i64,
        source: Source,
        fresh: Result<AchievementSet, AchievementsProblem>,
        matched_by: Option<String>,
    ) -> Result<AchievementsView, CoreError> {
        match fresh {
            Ok(set) => {
                self.keep_reading(game_id, &set)?;
                Ok(AchievementsView {
                    set: Some(set),
                    problem: None,
                    matched_by,
                })
            }
            Err(problem) => Ok(AchievementsView {
                set: self.last_reading(game_id, source)?,
                problem: Some(problem),
                matched_by,
            }),
        }
    }

    /// The Steam achievements of the app of a game.
    fn steam_achievements(
        &self,
        game_id: i64,
        app_id: u32,
        http: &dyn HttpClient,
        language: &str,
        force: bool,
    ) -> Result<AchievementsView, CoreError> {
        if let Some(set) = self.fresh_reading(game_id, Source::Steam, force)? {
            return Ok(AchievementsView {
                set: Some(set),
                problem: None,
                matched_by: None,
            });
        }
        let Some(key) = self.steam_key()? else {
            return Ok(AchievementsView::problem(AchievementsProblem::NoAccount));
        };
        let web = SteamWeb::new(http, &key);
        let steam_id = match self.steam_credentials(&web) {
            Ok(id) => id,
            Err(SteamProblem::NotSet) => {
                return Ok(AchievementsView::problem(AchievementsProblem::NoAccount))
            }
            Err(SteamProblem::KeyRefused) => {
                return Ok(AchievementsView::problem(AchievementsProblem::KeyRefused))
            }
            Err(_) => return Ok(AchievementsView::problem(AchievementsProblem::Offline)),
        };
        let fresh = SteamAchievements::new(http, &key)
            .achievements(steam_id, app_id, language)
            .map_err(|e| steam_problem(&e));
        self.view_of(game_id, Source::Steam, fresh, None)
    }
}
