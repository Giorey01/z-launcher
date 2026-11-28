//! Text and art of Nintendo Switch games without an account: one source of the metadata
//! orchestrator, made of titledb (this file) and the search of Nintendo of Europe's store
//! (`switch_eu`) for what titledb does not know.
//!
//! It runs only when the target has Switch games, so a library without any never downloads the
//! catalogue. The catalogue file of the app's language is downloaded once, kept as a compact
//! index and refreshed every few weeks (`zl_meta`); a game missing from it is looked for in the
//! English file. A game is found by the base title id its files name (RF-76 folds updates and DLC
//! into the base game by that id), else by its name. What is written follows the run's policy
//! (`crate::fill`): the texts, the icon as the cover, the banner as the hero and the screenshots.
//! The answer is remembered per game: "no match" is asked again only when the catalogue was
//! refreshed. The network is never used while the database is locked.

use std::cell::OnceCell;

use zl_config::switch as cfg;
use zl_db::{MediaKind, MediaSource, ScraperSource};
use zl_meta::{file_for_language, on_eshop_host, Field, SwitchGame, SwitchIndex, TitledbCache};
use zl_net::HttpClient;

use crate::art_files::{ArtFile, ArtHome};
use crate::error::CoreError;
use crate::fill::{Fill, TextValues};
use crate::libretro::now_secs;
use crate::scrape::{art_field, ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::types::GameEntry;
use crate::Service;

/// Platform id of the Nintendo Switch.
const SWITCH_PLATFORM: &str = "switch";

/// Failed games in a row after which the run stops as offline.
pub(crate) const OFFLINE_AFTER_FAILURES: u32 = 3;

/// Where the art of the Switch sources is kept and what it is called.
pub(crate) const SWITCH_ART: ArtHome = ArtHome {
    source: MediaSource::Eshop,
    folder: cfg::SWITCH_MEDIA_FOLDER,
};

/// The text fields titledb can fill.
const TEXT_FIELDS: [Field; 7] = [
    Field::Title,
    Field::Description,
    Field::ReleaseDate,
    Field::Developer,
    Field::Publisher,
    Field::Genres,
    Field::Players,
];

/// A Switch game of the library with the base title id its files name.
pub(crate) struct SwitchEntry {
    /// The game.
    pub game: GameEntry,
    /// The base title id (16 upper-case hex digits), when a file name carries one.
    pub title_id: Option<String>,
}

impl SwitchEntry {
    /// The names the game can be looked up by, best first.
    pub(crate) fn names(&self) -> Vec<String> {
        let mut names = vec![self.game.display_title.clone()];
        if self.game.title != self.game.display_title {
            names.push(self.game.title.clone());
        }
        names
    }
}

/// What a run shares across its games.
struct Run<'a> {
    /// The catalogue of the app's language.
    index: &'a SwitchIndex,
    /// The English catalogue, loaded when a game is missing from the first one (never, when the
    /// first one is the English one).
    english: OnceCell<Option<SwitchIndex>>,
    /// Whether the app's language has a catalogue of its own, so a missing game may be in the
    /// English one.
    has_other_catalogue: bool,
    /// The cache the catalogues come from.
    cache: &'a TitledbCache<'a>,
    /// Transport for the images.
    http: &'a dyn HttpClient,
    /// The time of the run, Unix seconds.
    now: i64,
    /// The policy of the run and what it wrote so far.
    fill: &'a Fill,
}

impl Run<'_> {
    /// The game for a library entry: from the catalogue of the app's language, else from the
    /// English one. An error when the index cannot be read.
    fn find(&self, entry: &SwitchEntry) -> Result<Option<SwitchGame>, zl_meta::MetaError> {
        let names = entry.names();
        let first = self.index.find(entry.title_id.as_deref(), &names)?;
        if first.is_some() || !self.has_other_catalogue {
            return Ok(first);
        }
        let english = self
            .english
            .get_or_init(|| self.cache.index_for(cfg::DEFAULT_TEXT_LANGUAGE).ok());
        match english {
            Some(index) => index.find(entry.title_id.as_deref(), &names),
            None => Ok(None),
        }
    }
}

/// The text titledb gives for a game.
fn values_of(game: &SwitchGame) -> TextValues {
    let genres = game.genres.join(", ");
    TextValues {
        title: Some(game.title.clone()),
        description: game.description.clone(),
        release_date: game.released.clone(),
        developer: game.developer.clone(),
        publisher: game.publisher.clone(),
        genres: Some(genres).filter(|g| !g.is_empty()),
        players: game.players,
        ..TextValues::default()
    }
}

impl Service {
    /// The Switch games of a target with their base title ids.
    pub(crate) fn switch_games(
        &self,
        target: &ScrapeTarget,
    ) -> Result<Vec<SwitchEntry>, CoreError> {
        let mut out = Vec::new();
        for game in self.target_games(target)? {
            if self.canonical_id(&game.platform_id) != SWITCH_PLATFORM {
                continue;
            }
            let mut names: Vec<String> = self
                .db()
                .game_files(game.id)?
                .iter()
                .filter_map(|f| f.path.rsplit(['/', '\\']).next().map(str::to_string))
                .collect();
            names.push(game.title.clone());
            let title_id = names
                .iter()
                .find_map(|n| zl_library::switch_base_title_id(n));
            out.push(SwitchEntry { game, title_id });
        }
        Ok(out)
    }

    /// The whole Switch source: titledb, then Nintendo of Europe's store for the games titledb
    /// does not know. The numbers are the sum: `updated` counts the games either gave something
    /// for, `not_found` those neither knew.
    pub(crate) fn run_switch(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let mut report = self.fill_from_titledb(target, http, progress, fill)?;
        if report.stopped.is_some() || report.games == 0 {
            return Ok(report);
        }
        let pause = std::time::Duration::from_millis(cfg::NINTENDO_EU_DELAY_MS);
        let eu = self.fill_from_nintendo_eu(target, http, progress, pause, fill)?;
        report.updated += eu.updated;
        report.images += eu.images;
        report.failed += eu.failed;
        report.not_found = report.not_found.saturating_sub(eu.updated);
        report.stopped = eu.stopped;
        Ok(report)
    }

    /// Fills the Switch games of `target` from titledb under the policy of `fill`. Downloads the
    /// catalogue through `http` (call it off the main thread). `updated` counts the games it
    /// knew, `complete` those left alone (nothing to write, or answered before), `images` the
    /// files saved.
    fn fill_from_titledb(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let games = self.switch_games(target)?;
        let mut report = ImageScrapeReport {
            games: u32::try_from(games.len()).unwrap_or(u32::MAX),
            ..ImageScrapeReport::default()
        };
        if games.is_empty() {
            return Ok(report);
        }
        let now = now_secs();
        let dir = self.data_dir.join(cfg::TITLEDB_CACHE_FOLDER);
        let cache = TitledbCache::new(http, &dir, now);
        let language = self.metadata_language();
        let Ok(index) = cache.index_for(&language) else {
            report.stopped = Some(ScrapeStop::Offline);
            return Ok(report);
        };
        let run = Run {
            index: &index,
            english: OnceCell::new(),
            has_other_catalogue: file_for_language(&language) != cfg::TITLEDB_DEFAULT_FILE,
            cache: &cache,
            http,
            now,
            fill,
        };
        self.titledb_loop(&run, &games, progress, &mut report)?;
        Ok(report)
    }

    /// The loop over the games; stops on cancel or when offline.
    fn titledb_loop(
        &self,
        run: &Run<'_>,
        games: &[SwitchEntry],
        progress: &dyn ScrapeProgress,
        report: &mut ImageScrapeReport,
    ) -> Result<(), CoreError> {
        let lookups = self.db().meta_lookups(ScraperSource::Switch.as_str())?;
        let mut failures_in_row = 0;
        for (n, entry) in games.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                return Ok(());
            }
            let settled = lookups.get(&entry.game.id).is_some_and(|r| {
                !run.fill.asks_again() && (r.matched || r.checked_at >= run.index.fetched_at)
            });
            if settled || !self.switch_wanted(entry.game.id, run.fill)? {
                report.complete += 1;
            } else if self.titledb_game(run, entry, report)? {
                failures_in_row = 0;
            } else {
                failures_in_row += 1;
            }
            if failures_in_row >= OFFLINE_AFTER_FAILURES {
                report.stopped = Some(ScrapeStop::Offline);
                return Ok(());
            }
            progress.on_game(u32::try_from(n + 1).unwrap_or(u32::MAX), report.games);
        }
        Ok(())
    }

    /// Whether the run may write any text field or the cover or hero of a game.
    pub(crate) fn switch_wanted(&self, game_id: i64, fill: &Fill) -> Result<bool, CoreError> {
        Ok(self.text_wanted(game_id, &TEXT_FIELDS, fill)?
            || self.wanted_art(game_id, fill)?.iter().any(is_switch_art))
    }

    /// Looks one game up and saves what it gives. False when its images failed to download.
    fn titledb_game(
        &self,
        run: &Run<'_>,
        entry: &SwitchEntry,
        report: &mut ImageScrapeReport,
    ) -> Result<bool, CoreError> {
        let game = &entry.game;
        let source = ScraperSource::Switch;
        let Ok(found) = run.find(entry) else {
            report.failed += 1;
            return Ok(false);
        };
        self.db()
            .record_meta_lookup(game.id, source.as_str(), found.is_some(), run.now)?;
        let Some(info) = found else {
            report.not_found += 1;
            return Ok(true);
        };
        self.apply_text(game.id, source, &values_of(&info), run.fill)?;
        let (saved, failed) = self.save_titledb_art(run, game, &info)?;
        report.updated += 1;
        report.images += saved;
        report.failed += u32::from(failed);
        Ok(!failed)
    }

    /// Downloads the icon (cover), banner (hero) and screenshots the run may write; the files
    /// saved and whether a download failed.
    fn save_titledb_art(
        &self,
        run: &Run<'_>,
        game: &GameEntry,
        info: &SwitchGame,
    ) -> Result<(u32, bool), CoreError> {
        let mut saved = 0;
        let mut failed = false;
        for (kind, replaces) in self.wanted_art(game.id, run.fill)? {
            let url = match kind {
                MediaKind::Icon => info.icon.as_deref(),
                MediaKind::Hero => info.banner.as_deref(),
                _ => None,
            };
            let Some(url) = url else { continue };
            let art = ArtFile {
                game,
                kind,
                url,
                number: 0,
                replaces,
            };
            if self.save_switch_art(run.http, &art).is_ok() {
                run.fill.wrote(game.id, art_field(kind));
                saved += 1;
            } else {
                failed = true;
            }
        }
        if self.wants_switch_screenshots(game.id, run.fill)? {
            saved += self.save_screenshots_of(run.http, game, &info.screenshots);
        }
        Ok((saved, failed))
    }

    /// Whether a game has no screenshot yet (or the run asks again).
    fn wants_switch_screenshots(&self, game_id: i64, fill: &Fill) -> Result<bool, CoreError> {
        let rows = self.db().game_media(game_id)?;
        Ok(fill.asks_again() || !rows.iter().any(|r| r.kind == MediaKind::Screenshot))
    }

    /// Downloads one picture of the eShop (or Nintendo's media) and records it.
    pub(crate) fn save_switch_art(
        &self,
        http: &dyn HttpClient,
        art: &ArtFile<'_>,
    ) -> Result<(), CoreError> {
        let headers = [("User-Agent", zl_config::media::HTTP_USER_AGENT)];
        self.save_downloaded(http, SWITCH_ART, art, &headers)
    }

    /// Downloads `urls` as the screenshots of a game; how many were saved. A screenshot that
    /// fails is skipped, the others are still saved.
    fn save_screenshots_of(&self, http: &dyn HttpClient, game: &GameEntry, urls: &[String]) -> u32 {
        let mut saved = 0;
        for (number, url) in urls.iter().filter(|u| on_eshop_host(u)).enumerate() {
            let art = ArtFile {
                game,
                kind: MediaKind::Screenshot,
                url,
                number,
                replaces: false,
            };
            saved += u32::from(self.save_switch_art(http, &art).is_ok());
        }
        saved
    }
}

/// Whether an art kind the run may write is one titledb has (cover or hero).
fn is_switch_art((kind, _): &(MediaKind, bool)) -> bool {
    matches!(kind, MediaKind::Icon | MediaKind::Hero)
}
