//! The metadata orchestrator (RF-18, RF-19): one entry point that runs the enabled sources in the
//! user's priority order over a target and fills each field from the first source that has it.
//!
//! The triggers of the app (a scan that added games, the hashing that finished, the user's "Run
//! now") all come here as a [`MetaTrigger`]. The automatic triggers (after a scan: art, Steam
//! store details and HowLongToBeat times of the new games; after hashing: the checksum catalogue)
//! only ever fill empty fields; the
//! user's run follows the saved mode and fields. What may be written is decided by
//! `zl_meta::decide` (see `crate::fill`), the order and the connection rule by
//! `zl_meta::plan_sources`; the user's own edits are never overwritten, in any mode. The
//! result is one report with the numbers of each source and why it stopped, never a sentence.

use std::collections::HashSet;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use zl_config::{media as media_cfg, meta as cfg, steam as steam_cfg};
use zl_db::ScraperSource;
use zl_meta::{plan_sources, FillPolicy, Pacing};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::fill::Fill;
use crate::libretro::now_secs;
use crate::meta_progress::Tracker;
use crate::scrape::{ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::screenscraper::{ScreenScraperReport, ScreenScraperStop};
use crate::types::ScraperConfig;
use crate::Service;

/// What started a metadata run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaTrigger {
    /// The user's "Run now" on a target: every enabled source, the saved mode and fields.
    Manual(ScrapeTarget),
    /// A scan added games at or after this Unix time: their art, the store details of the Steam
    /// ones and their HowLongToBeat times, empty fields only.
    AfterScan(i64),
    /// The hashing finished: the checksum catalogue for the library, empty fields only.
    AfterHashing,
}

/// How a source ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    /// It went through every game.
    Done,
    /// It needs a key the user has not set.
    MissingKey,
    /// Its service refused the key.
    KeyRefused,
    /// The network failed.
    Offline,
    /// The user stopped the run.
    Cancelled,
    /// It was left out: it needs the network and downloads wait for an unmetered connection.
    Metered,
    /// Its service kept refusing with "too many requests": the run stopped, try again later.
    RateLimited,
    /// It cannot be used: this build lacks its developer credentials, or its service is closed.
    Unavailable,
    /// Its daily allowance of requests is used up; it asks again the next day.
    QuotaReached,
}

/// What one source did in a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceReport {
    /// The source.
    pub source: ScraperSource,
    /// How it ended.
    pub status: SourceStatus,
    /// Games it knew.
    pub matched: u32,
    /// Of those, the games it knew only by their name (no checksum matched).
    pub by_name: u32,
    /// Fields it wrote (text fields and images).
    pub filled: u32,
    /// Games it had nothing for.
    pub not_found: u32,
    /// Games or platforms that failed.
    pub failed: u32,
}

impl SourceReport {
    /// A report with no numbers yet.
    fn new(source: ScraperSource, status: SourceStatus) -> SourceReport {
        SourceReport {
            source,
            status,
            matched: 0,
            by_name: 0,
            filled: 0,
            not_found: 0,
            failed: 0,
        }
    }
}

/// The result of a run: one entry per source that was asked or left out.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetaReport {
    /// Games the target covers.
    pub games: u32,
    /// The sources, in the order they ran, those left out for the connection last.
    pub sources: Vec<SourceReport>,
}

/// What a trigger asks: the games, how fields are filled, and the sources it narrows to.
struct Request {
    /// The games.
    target: ScrapeTarget,
    /// How fields are filled.
    policy: FillPolicy,
    /// The sources the trigger is limited to, `None` for all enabled ones.
    only: Option<Vec<ScraperSource>>,
}

/// What the sources of one run share.
struct Run<'a> {
    /// The games.
    target: &'a ScrapeTarget,
    /// The sources of the run.
    sources: &'a [ScraperSource],
    /// The network.
    http: &'a dyn HttpClient,
    /// The progress of every source.
    tracker: &'a Tracker<'a>,
    /// The fields written so far.
    fill: &'a Fill,
    /// The sources that ended, for those that wait for another.
    ended: Ended,
}

/// The sources of a run that have ended, with what is needed to wait for one.
#[derive(Default)]
struct Ended {
    /// The sources that ended.
    done: Mutex<HashSet<ScraperSource>>,
    /// Woken when one more ends.
    changed: Condvar,
}

impl Ended {
    /// Records that `source` ended and wakes the sources waiting.
    fn mark(&self, source: ScraperSource) {
        self.done
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(source);
        self.changed.notify_all();
    }

    /// Waits until `source` ended, looking at `cancelled` every so often; false when it was
    /// cancelled first.
    fn wait_for(&self, source: ScraperSource, cancelled: &dyn Fn() -> bool) -> bool {
        let pause = Duration::from_millis(cfg::DEPENDENCY_POLL_MS);
        let mut done = self.done.lock().unwrap_or_else(PoisonError::into_inner);
        while !done.contains(&source) {
            if cancelled() {
                return false;
            }
            done = self
                .changed
                .wait_timeout(done, pause)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        true
    }
}

/// The source whose answers `source` builds on, when both run: libretro-thumbnails names the
/// images by the catalogue name libretro-database found for each game.
fn depends_on(source: ScraperSource) -> Option<ScraperSource> {
    (source == ScraperSource::Thumbnails).then_some(ScraperSource::LibretroDb)
}

/// The request of a trigger under the user's settings.
fn request_of(trigger: &MetaTrigger, config: &ScraperConfig) -> Request {
    match trigger {
        MetaTrigger::Manual(target) => Request {
            target: target.clone(),
            policy: FillPolicy {
                mode: config.mode,
                chosen: config.chosen_fields.clone(),
            },
            only: None,
        },
        MetaTrigger::AfterScan(since) => Request {
            target: ScrapeTarget::AddedSince(*since),
            policy: FillPolicy::missing_only(),
            // Art from SteamGridDB; for Steam games the store's description, dates and art (no key
            // needed); HowLongToBeat's times, paced and remembered per game.
            only: Some(vec![
                ScraperSource::SteamGridDb,
                ScraperSource::SteamStore,
                ScraperSource::Hltb,
            ]),
        },
        MetaTrigger::AfterHashing => Request {
            target: ScrapeTarget::All,
            policy: FillPolicy::missing_only(),
            only: Some(vec![ScraperSource::LibretroDb]),
        },
    }
}

/// The status a source that stopped early ends with.
fn status_of(stopped: Option<ScrapeStop>) -> SourceStatus {
    match stopped {
        None => SourceStatus::Done,
        Some(ScrapeStop::MissingKey) => SourceStatus::MissingKey,
        Some(ScrapeStop::KeyRefused) => SourceStatus::KeyRefused,
        Some(ScrapeStop::Offline) => SourceStatus::Offline,
        Some(ScrapeStop::Cancelled) => SourceStatus::Cancelled,
        Some(ScrapeStop::RateLimited) => SourceStatus::RateLimited,
    }
}

/// The status a ScreenScraper run that stopped early ends with.
fn status_of_screenscraper(stopped: Option<ScreenScraperStop>) -> SourceStatus {
    match stopped {
        None => SourceStatus::Done,
        Some(ScreenScraperStop::MissingAccount) => SourceStatus::MissingKey,
        Some(ScreenScraperStop::AccountRefused) => SourceStatus::KeyRefused,
        Some(ScreenScraperStop::Unavailable) => SourceStatus::Unavailable,
        Some(ScreenScraperStop::QuotaReached) => SourceStatus::QuotaReached,
        Some(ScreenScraperStop::Offline) => SourceStatus::Offline,
        Some(ScreenScraperStop::Cancelled) => SourceStatus::Cancelled,
    }
}

/// The report of ScreenScraper.
fn from_screenscraper(r: &ScreenScraperReport) -> SourceReport {
    SourceReport {
        matched: r.matched,
        not_found: r.not_found,
        failed: r.failed,
        ..SourceReport::new(
            ScraperSource::ScreenScraper,
            status_of_screenscraper(r.stopped),
        )
    }
}

/// The report of a source that went through `ImageScrapeReport` numbers.
fn from_images(source: ScraperSource, r: &ImageScrapeReport) -> SourceReport {
    SourceReport {
        matched: r.updated,
        not_found: r.not_found,
        failed: r.failed,
        ..SourceReport::new(source, status_of(r.stopped))
    }
}

impl Service {
    /// Runs the metadata sources a trigger asks, each on its own thread (they ask different
    /// hosts, and each keeps its own pace), and reports what each did. The user's order is the
    /// priority: when two sources have a value for the same field the better one's stays,
    /// whichever finishes first. `unmetered` is what the app says about the connection (the core
    /// decides whether to download). Downloads through `http`, so call it off the main thread;
    /// the database is never locked while the network is used.
    pub fn run_metadata(
        &self,
        trigger: &MetaTrigger,
        unmetered: bool,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
    ) -> Result<MetaReport, CoreError> {
        let config = self.scraper_config()?;
        let request = request_of(trigger, &config);
        let plan = plan_sources(
            &config.sources_order,
            &config.disabled_sources,
            request.only.as_deref(),
            config.wifi_only,
            unmetered,
        );
        let games = self.target_games(&request.target)?;
        let count = u32::try_from(games.len()).unwrap_or(u32::MAX);
        let tracker = Tracker::new(progress, &plan.run, &plan.metered, count);
        let fill = Fill::of_run(request.policy.clone(), plan.run.clone())
            .retrying(matches!(trigger, MetaTrigger::Manual(_)));
        let run = Run {
            target: &request.target,
            sources: &plan.run,
            http,
            tracker: &tracker,
            fill: &fill,
            ended: Ended::default(),
        };
        let mut report = MetaReport {
            games: count,
            sources: self.run_in_parallel(&plan.run, &run)?,
        };
        for source in plan.metered {
            report
                .sources
                .push(SourceReport::new(source, SourceStatus::Metered));
        }
        Ok(report)
    }

    /// Runs `sources` at once, one thread each, and returns their reports in the order given.
    /// The first failure of a source (a database error) is returned once every thread ended.
    fn run_in_parallel(
        &self,
        sources: &[ScraperSource],
        run: &Run<'_>,
    ) -> Result<Vec<SourceReport>, CoreError> {
        let results: Vec<Result<SourceReport, CoreError>> = std::thread::scope(|scope| {
            let handles: Vec<_> = sources
                .iter()
                .map(|source| scope.spawn(move || self.run_one(*source, run)))
                .collect();
            handles
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect()
        });
        results.into_iter().collect()
    }

    /// Runs one source of the run on the calling thread and tells the tracker how it ended.
    fn run_one(&self, source: ScraperSource, run: &Run<'_>) -> Result<SourceReport, CoreError> {
        let fill = run.fill.for_source(source);
        let progress = run.tracker.source(source);
        let result = self.run_after_its_dependency(source, run, &fill, &progress);
        run.ended.mark(source);
        let mut one = result?;
        one.filled += fill.count();
        run.tracker.ended(source, one.status);
        Ok(one)
    }

    /// Runs one source once the source it builds on, if it runs too, has ended.
    fn run_after_its_dependency(
        &self,
        source: ScraperSource,
        run: &Run<'_>,
        fill: &Fill,
        progress: &dyn ScrapeProgress,
    ) -> Result<SourceReport, CoreError> {
        let cancelled = || progress.is_cancelled();
        let ready = depends_on(source).is_none_or(|first| {
            !run.sources.contains(&first) || run.ended.wait_for(first, &cancelled)
        });
        if !ready || cancelled() {
            return Ok(SourceReport::new(source, SourceStatus::Cancelled));
        }
        self.run_source(source, run.target, run.http, progress, fill)
    }

    /// Runs one source over the target and sums it up.
    fn run_source(
        &self,
        source: ScraperSource,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        fill: &Fill,
    ) -> Result<SourceReport, CoreError> {
        Ok(match source {
            ScraperSource::SteamGridDb => {
                let pause = Duration::from_millis(media_cfg::SGDB_PAUSE_MS);
                let r = self.scrape_images_with(target, http, progress, pause, fill)?;
                from_images(source, &r)
            }
            ScraperSource::SteamStore => {
                let pause = Duration::from_millis(steam_cfg::STEAM_STORE_DELAY_MS);
                let r = self.fetch_steam_details_with(target, http, progress, pause, fill)?;
                from_images(source, &r)
            }
            ScraperSource::LibretroDb => {
                let r = self.fill_from_libretro_with(target, http, progress, now_secs(), fill)?;
                SourceReport {
                    matched: r.matched,
                    by_name: r.by_name,
                    not_found: r.not_found,
                    failed: r.failed_platforms,
                    ..SourceReport::new(source, status_of(r.stopped))
                }
            }
            ScraperSource::Hltb => {
                let r = self.fetch_hltb_with(target, http, progress, Pacing::default(), fill)?;
                SourceReport {
                    filled: r.updated,
                    ..from_images(source, &r)
                }
            }
            ScraperSource::ScreenScraper => {
                let r =
                    self.fill_from_screenscraper_with(target, http, progress, now_secs(), fill)?;
                from_screenscraper(&r)
            }
            ScraperSource::Switch | ScraperSource::GameTdb | ScraperSource::Thumbnails => {
                self.run_open_source(source, target, http, progress, fill)?
            }
            ScraperSource::Esde => self.run_esde(target, fill)?,
            ScraperSource::User => SourceReport::new(source, SourceStatus::Done),
        })
    }

    /// Runs one of the sources that need no account, over the target.
    fn run_open_source(
        &self,
        source: ScraperSource,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        fill: &Fill,
    ) -> Result<SourceReport, CoreError> {
        let report = match source {
            ScraperSource::Switch => self.run_switch(target, http, progress, fill)?,
            ScraperSource::GameTdb => self.fill_from_gametdb_with(target, http, progress, fill)?,
            _ => self.fill_from_thumbnails_with(target, http, progress, fill)?,
        };
        Ok(from_images(source, &report))
    }

    /// The ES-DE gamelists, for the games of the target.
    fn run_esde(&self, target: &ScrapeTarget, fill: &Fill) -> Result<SourceReport, CoreError> {
        let ids: HashSet<i64> = self
            .target_games(target)?
            .iter()
            .map(|game| game.id)
            .collect();
        let count = self.import_esde_with(Some(&ids), fill)?;
        Ok(SourceReport {
            matched: count.matched,
            ..SourceReport::new(ScraperSource::Esde, SourceStatus::Done)
        })
    }
}
