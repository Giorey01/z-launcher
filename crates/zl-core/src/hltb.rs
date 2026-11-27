//! How long a game takes to beat, from HowLongToBeat (RF-18, RF-30).
//!
//! Every game is looked up by its display title (the file name without tags), preferring the
//! entry on the game's platform. A confident match stores the three times and the site's id; "no
//! such game" and "several fit equally" are both remembered as a no-match, so the game is not
//! asked again unless the run replaces everything. An error is never remembered.
//!
//! The site has no official API, so the run is gentle: one request at a time with a pause
//! between them (inside the client), a wait after a 429 and one retry, and a stop as soon as the
//! site keeps refusing (`RateLimited`) or the network fails several games in a row (`Offline`).
//! The network is never used while the database is locked.

use std::time::Duration;

use zl_config::hltb as cfg;
use zl_db::{HltbTimes, ScraperSource};
use zl_meta::{site_platform, Choice, FillPolicy, HltbClient, HltbInfo, MetaError, Pacing};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::fill::Fill;
use crate::libretro::now_secs;
use crate::scrape::{ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::types::GameEntry;
use crate::Service;

/// What happened to one game.
enum Outcome {
    /// It was answered before and the run does not ask again, or it has no title to search.
    Skipped,
    /// The site has no entry for it, or several fit equally well.
    NoMatch,
    /// Its times were saved.
    Saved,
}

/// Why a game could not be answered.
enum Failure {
    /// The network, the site or the database failed for this game.
    Error,
    /// The site refused again right after the pause.
    RateLimited,
    /// The user cancelled while waiting.
    Cancelled,
}

/// The times of a match as they are stored, `None` when the entry has none of the three.
fn times_of(game_id: i64, info: &HltbInfo, at: i64) -> Option<HltbTimes> {
    if info.main.is_none() && info.extra.is_none() && info.complete.is_none() {
        return None;
    }
    Some(HltbTimes {
        game_id,
        hltb_id: info.id,
        main_hours: info.main,
        extra_hours: info.extra,
        complete_hours: info.complete,
        updated_at: at,
    })
}

impl Service {
    /// The times to beat a game, `None` when HowLongToBeat gave none.
    pub fn hltb_times(&self, game_id: i64) -> Result<Option<HltbTimes>, CoreError> {
        Ok(self.db().hltb_of(game_id)?)
    }

    /// Looks up the games of `target` on HowLongToBeat that have no times yet, waiting `pacing`
    /// between requests and after a 429.
    pub fn fetch_hltb(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        pacing: Pacing,
    ) -> Result<ImageScrapeReport, CoreError> {
        let fill = Fill::new(FillPolicy::missing_only());
        self.fetch_hltb_with(target, http, progress, pacing, &fill)
    }

    /// [`Service::fetch_hltb`] under the policy of `fill`.
    pub(crate) fn fetch_hltb_with(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        pacing: Pacing,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let games = self.target_games(target)?;
        let mut report = ImageScrapeReport {
            games: u32::try_from(games.len()).unwrap_or(u32::MAX),
            ..ImageScrapeReport::default()
        };
        let known = self.db().meta_lookups(ScraperSource::Hltb.as_str())?;
        let mut client = HltbClient::new(http, cfg::HLTB_BASE_URL, pacing);
        let mut failures_in_row = 0;
        for (index, game) in games.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                break;
            }
            let asked = known.contains_key(&game.id) && !fill.refreshes_all();
            match self.hltb_of_game(&mut client, game, asked, progress) {
                Ok(outcome) => {
                    failures_in_row = 0;
                    count(&mut report, &outcome);
                }
                Err(failure) => {
                    if !matches!(failure, Failure::Cancelled) {
                        report.failed += 1;
                    }
                    failures_in_row += 1;
                    report.stopped = stop_of(&failure, failures_in_row);
                }
            }
            if report.stopped.is_some() {
                break;
            }
            let done = u32::try_from(index + 1).unwrap_or(u32::MAX);
            progress.on_game(done, report.games);
        }
        Ok(report)
    }

    /// Asks about one game (unless `already_asked`) and saves what the site says.
    fn hltb_of_game(
        &self,
        client: &mut HltbClient<'_>,
        game: &GameEntry,
        already_asked: bool,
        progress: &dyn ScrapeProgress,
    ) -> Result<Outcome, Failure> {
        let source = ScraperSource::Hltb.as_str();
        let title = game.display_title.trim();
        if title.is_empty() || game.missing || already_asked {
            return Ok(Outcome::Skipped);
        }
        let platform = site_platform(&game.platform_id);
        let choice = lookup_patiently(client, title, platform.as_deref(), progress)?;
        let at = now_secs();
        let times = match &choice {
            Choice::Found(info) => times_of(game.id, info, at),
            Choice::Ambiguous | Choice::NoMatch => None,
        };
        let db = self.db();
        db.record_meta_lookup(game.id, source, times.is_some(), at)
            .map_err(|_| Failure::Error)?;
        let Some(times) = times else {
            return Ok(Outcome::NoMatch);
        };
        db.set_hltb(&times).map_err(|_| Failure::Error)?;
        Ok(Outcome::Saved)
    }
}

/// One lookup; after a 429 it waits out the pause (noticing a cancel) and asks once more.
fn lookup_patiently(
    client: &mut HltbClient<'_>,
    title: &str,
    platform: Option<&str>,
    progress: &dyn ScrapeProgress,
) -> Result<Choice, Failure> {
    match client.lookup(title, platform) {
        Ok(choice) => Ok(choice),
        Err(MetaError::RateLimited) => {
            wait_cancellable(client.pause_left(), progress)?;
            match client.lookup(title, platform) {
                Ok(choice) => Ok(choice),
                Err(MetaError::RateLimited) => Err(Failure::RateLimited),
                Err(_) => Err(Failure::Error),
            }
        }
        Err(_) => Err(Failure::Error),
    }
}

/// Sleeps `total`, in slices so that a cancel is noticed within one slice.
fn wait_cancellable(total: Duration, progress: &dyn ScrapeProgress) -> Result<(), Failure> {
    let slice = Duration::from_millis(cfg::HLTB_WAIT_SLICE_MS);
    let mut left = total;
    while !left.is_zero() {
        if progress.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let step = left.min(slice);
        std::thread::sleep(step);
        left -= step;
    }
    Ok(())
}

/// Why the run stops after this failure, `None` to go on with the next game.
fn stop_of(failure: &Failure, failures_in_row: u32) -> Option<ScrapeStop> {
    match failure {
        Failure::RateLimited => Some(ScrapeStop::RateLimited),
        Failure::Cancelled => Some(ScrapeStop::Cancelled),
        Failure::Error if failures_in_row >= cfg::HLTB_STOP_AFTER_FAILURES => {
            Some(ScrapeStop::Offline)
        }
        Failure::Error => None,
    }
}

/// Adds one game's outcome to the report.
fn count(report: &mut ImageScrapeReport, outcome: &Outcome) {
    match outcome {
        Outcome::Skipped => report.complete += 1,
        Outcome::NoMatch => report.not_found += 1,
        Outcome::Saved => report.updated += 1,
    }
}
