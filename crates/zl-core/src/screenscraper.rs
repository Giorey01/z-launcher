//! ScreenScraper as a source of the metadata orchestrator: the build's developer credentials, the
//! user's account, and the run over the games of a target.
//!
//! Two kinds of credentials are involved. The developer's (`devid`, `devpassword`, `softname`)
//! come from the build, are given to the core at start with [`Service::set_screenscraper_developer`]
//! and are never stored: without them the source reports itself unavailable and asks nothing.
//! The user's account (name and password) lives in the secret store, like the other keys.
//!
//! A run is sequential and goes at the pace of `zl_config::screenscraper::PAUSE_MS`. It stops
//! cleanly, with a code, when the account is refused, the service is unavailable, or the daily
//! quota is used up; the day of the quota is remembered, so the next run of that day asks nothing.
//! What was asked of each game is recorded (`meta_lookups`), as the other sources do.

use std::collections::HashMap;
use std::sync::PoisonError;
use std::time::Duration;

use zl_config::screenscraper as cfg;
use zl_db::{LookupRecord, ScraperSource};
use zl_meta::{
    MetaError, ScreenScraper, ScreenScraperAccount, ScreenScraperDeveloper, ScreenScraperQuota,
};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::fill::Fill;
use crate::scrape::{ScrapeProgress, ScrapeTarget};
use crate::secrets::{SECRET_SCREENSCRAPER_PASSWORD, SECRET_SCREENSCRAPER_USER};
use crate::Service;

/// Setting key of the day (days since the Unix epoch) on which the quota was used up.
const KEY_QUOTA_DAY: &str = "screenscraper.quota_day";

/// A value without its outer spaces, `None` when nothing is left.
fn non_blank(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|v| !v.is_empty())
}

/// What the app gave the core about ScreenScraper: the build's credentials and the language.
#[derive(Default)]
pub(crate) struct Setup {
    /// The developer credentials, `None` in a build without them.
    pub(crate) developer: Option<ScreenScraperDeveloper>,
    /// Two-letter language of the texts to prefer; empty until the app says.
    pub(crate) language: String,
}

/// Why a run of ScreenScraper ended before the last game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenScraperStop {
    /// The user has not set an account.
    MissingAccount,
    /// ScreenScraper refused the account.
    AccountRefused,
    /// This build has no developer credentials, they are refused, or the service is closed.
    Unavailable,
    /// The requests allowed for the day are used up.
    QuotaReached,
    /// Several games in a row failed on the network.
    Offline,
    /// The user cancelled.
    Cancelled,
}

/// The numbers of a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScreenScraperReport {
    /// Games the run covered.
    pub games: u32,
    /// Games ScreenScraper knows.
    pub matched: u32,
    /// Games it does not know (remembered).
    pub not_found: u32,
    /// Games that failed on the network.
    pub failed: u32,
    /// Why the run ended early.
    pub stopped: Option<ScreenScraperStop>,
}

/// The answer to an account check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountCheck {
    /// ScreenScraper accepts the account.
    Valid,
    /// ScreenScraper refuses the account.
    Refused,
    /// This build cannot use ScreenScraper (no developer credentials, or they are refused).
    Unavailable,
    /// ScreenScraper could not be reached.
    Offline,
}

/// What the settings page shows about ScreenScraper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenScraperState {
    /// Whether this build has developer credentials.
    pub available: bool,
    /// The user's name, when an account is stored (the password is never given back).
    pub user: Option<String>,
}

/// What a run needs, shared by the games.
pub(crate) struct Run<'a> {
    /// The client.
    pub(crate) client: ScreenScraper<'a>,
    /// The policy of the run and what it wrote.
    pub(crate) fill: &'a Fill,
    /// What each game was asked before.
    pub(crate) lookups: HashMap<i64, LookupRecord>,
    /// The time of the run, Unix seconds.
    pub(crate) now: i64,
}

impl Service {
    /// Gives the core the developer credentials of this build (any blank part means a build
    /// without them). Returns whether ScreenScraper can be used. They are kept in memory only.
    pub fn set_screenscraper_developer(&self, id: &str, password: &str, software: &str) -> bool {
        let developer = ScreenScraperDeveloper::new(id, password, software);
        let usable = developer.is_some();
        self.screenscraper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .developer = developer;
        usable
    }

    /// Tells the core the language (two letters, `it` or `en`) of the texts to prefer.
    pub fn set_metadata_language(&self, language: &str) {
        self.screenscraper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .language = language.trim().to_lowercase();
    }

    /// Whether this build can use ScreenScraper, and the stored account's name.
    pub fn screenscraper_state(&self) -> ScreenScraperState {
        ScreenScraperState {
            available: self.screenscraper_developer().is_some(),
            user: self.secret(SECRET_SCREENSCRAPER_USER),
        }
    }

    /// Stores the user's account. With `user` and `password` both `None` the account is removed;
    /// with a `user` and no `password` the stored password is kept. `InvalidInput` when a value
    /// is blank or too long, or there is no password at all.
    pub fn set_screenscraper_account(
        &self,
        user: Option<&str>,
        password: Option<&str>,
    ) -> Result<(), CoreError> {
        let (user, password) = (non_blank(user), non_blank(password));
        let kept = self.secret(SECRET_SCREENSCRAPER_PASSWORD);
        let password = password.map(str::to_string).or_else(|| user.and(kept));
        if user.is_some() != password.is_some() {
            return Err(CoreError::InvalidInput);
        }
        let too_long = |v: &str| v.chars().count() > cfg::MAX_ACCOUNT_FIELD_LEN;
        if user.is_some_and(too_long) || password.as_deref().is_some_and(too_long) {
            return Err(CoreError::InvalidInput);
        }
        self.set_secret(SECRET_SCREENSCRAPER_USER, user)?;
        self.set_secret(SECRET_SCREENSCRAPER_PASSWORD, password.as_deref())
    }

    /// Asks ScreenScraper whether it accepts the account (nothing is stored). Without a
    /// `password` the stored one is used.
    pub fn check_screenscraper_account(
        &self,
        user: &str,
        password: Option<&str>,
        http: &dyn HttpClient,
    ) -> AccountCheck {
        let Some(developer) = self.screenscraper_developer() else {
            return AccountCheck::Unavailable;
        };
        let password = password
            .map(str::to_string)
            .filter(|p| !p.trim().is_empty())
            .or_else(|| self.secret(SECRET_SCREENSCRAPER_PASSWORD));
        let Some(password) = password else {
            return AccountCheck::Refused;
        };
        let account = ScreenScraperAccount {
            user: user.trim().to_string(),
            password: password.trim().to_string(),
        };
        let client = ScreenScraper::new(http, &developer, &account, &self.metadata_language());
        match client.check_account() {
            Ok(_) => AccountCheck::Valid,
            Err(MetaError::AuthRequired { .. }) => AccountCheck::Refused,
            Err(MetaError::Unavailable { .. }) => AccountCheck::Unavailable,
            Err(_) => AccountCheck::Offline,
        }
    }

    /// The developer credentials of this build, if it has them.
    fn screenscraper_developer(&self) -> Option<ScreenScraperDeveloper> {
        self.screenscraper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .developer
            .clone()
    }

    /// The language of the texts to prefer.
    pub(crate) fn metadata_language(&self) -> String {
        let language = self
            .screenscraper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .language
            .clone();
        if language.is_empty() {
            cfg::FALLBACK_LANGUAGE.to_string()
        } else {
            language
        }
    }

    /// The stored account, if the user set one.
    fn screenscraper_account(&self) -> Option<ScreenScraperAccount> {
        Some(ScreenScraperAccount {
            user: self.secret(SECRET_SCREENSCRAPER_USER)?,
            password: self.secret(SECRET_SCREENSCRAPER_PASSWORD)?,
        })
    }

    /// Whether the quota was used up today (a day counted from the Unix epoch, UTC).
    fn quota_spent_today(&self, now: i64) -> Result<bool, CoreError> {
        let saved = self.db().setting(KEY_QUOTA_DAY)?;
        Ok(saved.and_then(|s| s.parse::<i64>().ok()) == Some(now / cfg::QUOTA_DAY_SECS))
    }

    /// Remembers that the quota is used up today.
    fn spend_quota(&self, now: i64) -> Result<(), CoreError> {
        let day = (now / cfg::QUOTA_DAY_SECS).to_string();
        Ok(self.db().set_setting(KEY_QUOTA_DAY, &day)?)
    }

    /// Fills the fields and the art of the games of `target` from ScreenScraper, the fields the
    /// policy of `fill` allows. Downloads through `http`, so call it off the main thread; the
    /// database is never locked while the network is used.
    pub(crate) fn fill_from_screenscraper_with(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        now: i64,
        fill: &Fill,
    ) -> Result<ScreenScraperReport, CoreError> {
        let games = self.target_games(target)?;
        let mut report = ScreenScraperReport {
            games: u32::try_from(games.len()).unwrap_or(u32::MAX),
            ..ScreenScraperReport::default()
        };
        report.stopped = self.cannot_start(now)?;
        if report.stopped.is_some() {
            return Ok(report);
        }
        let (Some(developer), Some(account)) =
            (self.screenscraper_developer(), self.screenscraper_account())
        else {
            return Ok(report);
        };
        let language = self.metadata_language();
        let lookups = self
            .db()
            .meta_lookups(ScraperSource::ScreenScraper.as_str())?;
        let run = Run {
            client: ScreenScraper::new(http, &developer, &account, &language),
            fill,
            lookups,
            now,
        };
        self.run_games(&run, &games, progress, &mut report)?;
        Ok(report)
    }

    /// Why a run cannot even start: no developer credentials, no account, or the quota spent.
    fn cannot_start(&self, now: i64) -> Result<Option<ScreenScraperStop>, CoreError> {
        Ok(if self.screenscraper_developer().is_none() {
            Some(ScreenScraperStop::Unavailable)
        } else if self.screenscraper_account().is_none() {
            Some(ScreenScraperStop::MissingAccount)
        } else if self.quota_spent_today(now)? {
            Some(ScreenScraperStop::QuotaReached)
        } else {
            None
        })
    }

    /// The loop over the games; stops on cancel, a refusal, the quota, or when offline.
    fn run_games(
        &self,
        run: &Run<'_>,
        games: &[crate::types::GameEntry],
        progress: &dyn ScrapeProgress,
        report: &mut ScreenScraperReport,
    ) -> Result<(), CoreError> {
        let pause = Duration::from_millis(cfg::PAUSE_MS);
        let mut failures_in_row = 0;
        for (index, game) in games.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScreenScraperStop::Cancelled);
                return Ok(());
            }
            match self.screenscraper_game(run, game) {
                Ok(outcome) => {
                    failures_in_row = 0;
                    outcome.count_into(report);
                    if outcome.quota.is_some_and(|q| q.reached()) {
                        return self.stop_for_quota(run.now, report);
                    }
                }
                Err(MetaError::QuotaExceeded { .. }) => {
                    return self.stop_for_quota(run.now, report);
                }
                Err(MetaError::AuthRequired { .. }) => {
                    report.stopped = Some(ScreenScraperStop::AccountRefused);
                    return Ok(());
                }
                Err(MetaError::Unavailable { .. }) => {
                    report.stopped = Some(ScreenScraperStop::Unavailable);
                    return Ok(());
                }
                Err(_) => {
                    report.failed += 1;
                    failures_in_row += 1;
                    if failures_in_row >= cfg::OFFLINE_AFTER_FAILURES {
                        report.stopped = Some(ScreenScraperStop::Offline);
                        return Ok(());
                    }
                }
            }
            progress.on_game(u32::try_from(index + 1).unwrap_or(u32::MAX), report.games);
            if index + 1 < games.len() {
                std::thread::sleep(pause);
            }
        }
        Ok(())
    }

    /// Ends the run with the quota reached and remembers the day.
    fn stop_for_quota(&self, now: i64, report: &mut ScreenScraperReport) -> Result<(), CoreError> {
        report.stopped = Some(ScreenScraperStop::QuotaReached);
        self.spend_quota(now)
    }
}

/// What happened to one game, and the limits its answer stated.
pub(crate) struct GameOutcome {
    /// What was done.
    pub(crate) result: GameResult,
    /// The account's limits, when the answer gave them.
    pub(crate) quota: Option<ScreenScraperQuota>,
}

/// What a game came to.
pub(crate) enum GameResult {
    /// Not asked: asked before, nothing to write, or nothing to ask with.
    Skipped,
    /// ScreenScraper does not know it.
    NotFound,
    /// ScreenScraper knows it.
    Matched,
}

impl GameOutcome {
    /// Adds the outcome to the report.
    fn count_into(&self, report: &mut ScreenScraperReport) {
        match self.result {
            GameResult::Skipped => {}
            GameResult::NotFound => report.not_found += 1,
            GameResult::Matched => report.matched += 1,
        }
    }
}
