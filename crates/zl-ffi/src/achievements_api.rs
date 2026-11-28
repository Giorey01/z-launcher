//! The achievements half of the [`Core`] object: the RetroAchievements account, the
//! achievements of a game (RetroAchievements or Steam), the count for the badge, matching by
//! hand, and the check after a session.

use std::path::Path;

use zl_achievements as ach;
use zl_core as core;
use zl_net::UreqClient;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// Where a set of achievements comes from.
    AchievementSource <=> ach::Source { Ra, Steam }
}
mirror_enum! {
    /// Why the achievements of a game could not be shown.
    AchievementsProblem <=> core::AchievementsProblem {
        NoAccount, KeyRefused, Unsupported, HashFailed, NotMatched, PrivateProfile,
        NoAchievements, Offline,
    }
}
mirror_record! {
    /// One achievement and whether the user has it.
    Achievement <=> ach::Achievement {
        /// Id in the service.
        plain id: String,
        /// Title.
        plain title: String,
        /// What to do to win it.
        plain description: String,
        /// Points it gives (0 on Steam).
        plain points: u32,
        /// Address of the colour icon.
        plain icon_url: String,
        /// Address of the grey icon of a locked one.
        plain icon_locked_url: String,
        /// The user has it.
        plain unlocked: bool,
        /// The user won it in hardcore mode.
        plain hardcore: bool,
        /// When the user won it, Unix seconds.
        opt unlocked_at: i64,
        /// Share of the players that have it, 0 to 100.
        opt rarity: f32,
    }
}
mirror_record! {
    /// The achievements of a game with the progress of the user.
    AchievementSet <=> ach::AchievementSet {
        /// The service.
        plain source: AchievementSource,
        /// Id of the game in the service.
        plain game_id: i64,
        /// Title of the game in the service.
        plain title: String,
        /// The achievements, in the order of the service.
        list achievements: Achievement,
    }
}
mirror_record! {
    /// The achievements of a game as the tab draws them.
    AchievementsView <=> core::AchievementsView {
        /// The set, from the service or from the cache.
        opt set: AchievementSet,
        /// Why there is no set, or why it may be out of date.
        opt problem: AchievementsProblem,
        /// How the game was matched with RetroAchievements: `hash` or `manual`.
        opt matched_by: String,
    }
}
mirror_record! {
    /// What is configured for RetroAchievements (the key itself never goes back to the UI).
    RaAccount <=> core::RaAccount {
        /// Whether a key is stored.
        plain has_key: bool,
        /// The user's name on the site.
        opt user: String,
    }
}
mirror_record! {
    /// An achievement the user won since the last reading.
    NewUnlock <=> core::NewUnlock {
        /// Its title.
        plain title: String,
        /// Points it gives.
        plain points: u32,
    }
}
mirror_record! {
    /// A game of the RetroAchievements list of a console.
    RaGameHit <=> ach::RaGameHit {
        /// Game id.
        plain id: i64,
        /// Title.
        plain title: String,
        /// Achievements in its set.
        plain achievements: u32,
        /// Address of its icon.
        plain icon_url: String,
    }
}

#[uniffi::export]
impl Core {
    /// The stored RetroAchievements account.
    pub fn ra_account(&self) -> Res<RaAccount> {
        Ok(self.service().ra_account()?.into())
    }

    /// Stores the name and the Web API key; `None` keeps a value, blank removes it. A name or a
    /// key with spaces is `InvalidInput`.
    pub fn set_ra_account(&self, user: Option<String>, key: Option<String>) -> Res<()> {
        Ok(self
            .service()
            .set_ra_account(user.as_deref(), key.as_deref())?)
    }

    /// Checks the stored account against RetroAchievements (network call); `None` when it works.
    pub fn check_ra_account(&self) -> Res<Option<AchievementsProblem>> {
        let problem = self.service().check_ra_account(&UreqClient::new())?;
        Ok(problem.map(Into::into))
    }

    /// The achievements of a game. The cache answers while it is fresh unless `force`;
    /// `language` is the Steam name of the app's language (`english`, `italian`). Blocks: call it
    /// off the main thread.
    pub fn achievements(
        &self,
        game_id: i64,
        language: String,
        force: bool,
    ) -> Res<AchievementsView> {
        let view = self
            .service()
            .achievements(game_id, &UreqClient::new(), &language, force)?;
        Ok(view.into())
    }

    /// The count for the badge of a game ("12/40") from the last reading; no network.
    pub fn achievements_badge(&self, game_id: i64) -> Res<Option<String>> {
        Ok(self.service().achievements_badge(game_id)?)
    }

    /// The games of the RetroAchievements list of the game's console that match `query`.
    /// Blocks: call it off the main thread.
    pub fn ra_search(&self, game_id: i64, query: String) -> Res<Vec<RaGameHit>> {
        let hits = self
            .service()
            .ra_search(game_id, &query, &UreqClient::new())?;
        Ok(hits.into_iter().map(Into::into).collect())
    }

    /// Matches a game with the RetroAchievements game `ra_game_id` by hand; `None` drops the
    /// match so the hash decides again.
    pub fn ra_match(&self, game_id: i64, ra_game_id: Option<i64>) -> Res<()> {
        Ok(self.service().ra_match(game_id, ra_game_id)?)
    }

    /// Reads the achievements of a game again after a session and returns what was won since
    /// the previous reading. Blocks: call it off the main thread.
    pub fn achievements_after_session(
        &self,
        game_id: i64,
        language: String,
    ) -> Res<Vec<NewUnlock>> {
        let news =
            self.service()
                .achievements_after_session(game_id, &UreqClient::new(), &language)?;
        Ok(news.into_iter().map(Into::into).collect())
    }
}

/// The RetroAchievements hash of the file at `path` as a game of the platform `platform_id`,
/// `None` when the platform has no console or the file cannot be hashed.
#[uniffi::export]
pub fn ra_hash_of_file(platform_id: String, path: String) -> Option<String> {
    let console = ach::console_of(&platform_id)?;
    ach::hash_rom(console, Path::new(&path)).ok()
}

/// The ids of the platforms whose games can have RetroAchievements.
#[uniffi::export]
pub fn ra_platforms() -> Vec<String> {
    ach::platforms().map(str::to_string).collect()
}

/// How many titles of newly unlocked achievements a notice lists before the dots.
#[uniffi::export]
pub fn achievements_news_max_titles() -> u32 {
    u32::try_from(zl_config::achievements::NEWS_MAX_TITLES).unwrap_or(u32::MAX)
}
