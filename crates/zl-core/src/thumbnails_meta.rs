//! Art from libretro-thumbnails, named after the catalogue: one source of the metadata
//! orchestrator, for the games of the platforms libretro-database covers.
//!
//! A game libretro-database matched is asked for by the catalogue name it matched (kept by that
//! source), straight from the server. Any other game, and a catalogue name the server has no file
//! for, is looked for among the names listed in the server's folder (read once, kept on disk,
//! refreshed every few weeks) with the same name rules. The box art becomes the cover; the
//! in-game snapshot and the title screen become screenshots. A file the server does not have
//! (404) is remembered: the game is not asked again until the refresh period has passed or the
//! run asks again. A network error is never remembered. The network is never used while the
//! database is locked.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use zl_config::thumbnails as cfg;
use zl_db::{MediaKind, MediaSource, ScraperSource};
use zl_meta::{
    fetch_image, system_of, thumb_url, Field, MetaError, ThumbIndex, ThumbKind, Thumbnails,
};
use zl_net::HttpClient;

use crate::art_files::{ArtFile, ArtHome};
use crate::error::CoreError;
use crate::fill::Fill;
use crate::libretro::{names_of, now_secs};
use crate::scrape::{ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::types::GameEntry;
use crate::Service;

/// Where the images are kept and what they are called.
const THUMBNAILS_ART: ArtHome = ArtHome {
    source: MediaSource::Thumbnails,
    folder: cfg::THUMBNAILS_MEDIA_FOLDER,
};

/// The listings read in a run, by system folder and kind; `None` when the server has no such
/// folder.
type Listings = RefCell<HashMap<(String, &'static str), Option<Rc<ThumbIndex>>>>;

/// What a run shares across its games.
struct Run<'a> {
    /// Transport for the images.
    http: &'a dyn HttpClient,
    /// The listings of the server's folders.
    thumbs: Thumbnails<'a>,
    /// The policy of the run and what it wrote so far.
    fill: &'a Fill,
    /// The time of the run, Unix seconds.
    now: i64,
    /// The listings read in this run.
    indexes: Listings,
}

/// What a game needs and where it looks.
struct Wanted {
    /// The folder of the system on the server.
    system: &'static str,
    /// The catalogue name libretro-database gave the game, if it did.
    dat: Option<String>,
    /// The names the game can be looked up by, best first.
    names: Vec<String>,
    /// The cover is wanted; whether it replaces the other unprotected covers.
    cover: Option<bool>,
    /// The game has no screenshot yet.
    shots: bool,
}

/// One image found for a game.
struct Found {
    /// What it is.
    kind: ThumbKind,
    /// Its address.
    url: String,
    /// Its bytes.
    bytes: Vec<u8>,
}

impl Run<'_> {
    /// The images of the folder of `kind` in `system`, read once per run.
    fn index(&self, system: &str, kind: ThumbKind) -> Result<Option<Rc<ThumbIndex>>, MetaError> {
        let key = (system.to_string(), kind.folder());
        if let Some(held) = self.indexes.borrow().get(&key) {
            return Ok(held.clone());
        }
        let built = self
            .thumbs
            .index_for(system, kind)?
            .map(|(index, _)| Rc::new(index));
        self.indexes.borrow_mut().insert(key, built.clone());
        Ok(built)
    }

    /// The image of `kind` for a game: by the catalogue name straight away, else by the names in
    /// the listing. `Ok(None)` when the server has none.
    fn picture(&self, wanted: &Wanted, kind: ThumbKind) -> Result<Option<Found>, MetaError> {
        let folder = kind.folder();
        if let Some(dat) = &wanted.dat {
            let url = thumb_url(wanted.system, folder, dat);
            if let Some(bytes) = fetch_image(self.http, &url)? {
                return Ok(Some(Found { kind, url, bytes }));
            }
        }
        let Some(index) = self.index(wanted.system, kind)? else {
            return Ok(None);
        };
        let names: Vec<String> = wanted.dat.iter().chain(&wanted.names).cloned().collect();
        let Some(file) = index
            .find(&names)
            .filter(|f| Some(*f) != wanted.dat.as_deref())
        else {
            return Ok(None);
        };
        let url = thumb_url(wanted.system, folder, file);
        Ok(fetch_image(self.http, &url)?.map(|bytes| Found { kind, url, bytes }))
    }
}

impl Service {
    /// What a game wants from the server, `None` when it wants nothing (no covered platform,
    /// nothing to fill, or answered before and not due again).
    fn thumbnails_wanted(
        &self,
        game: &GameEntry,
        lookups: &HashMap<i64, zl_db::LookupRecord>,
        dat_names: &HashMap<i64, String>,
        run: &Run<'_>,
    ) -> Result<Option<Wanted>, CoreError> {
        let Some(system) = system_of(&self.canonical_id(&game.platform_id)) else {
            return Ok(None);
        };
        let due = match lookups.get(&game.id) {
            None => true,
            Some(r) => {
                run.fill.asks_again()
                    || (!r.matched && run.now - r.checked_at >= cfg::THUMBNAILS_REFRESH_SECS)
            }
        };
        let cover = self
            .wanted_art(game.id, run.fill)?
            .into_iter()
            .find(|(kind, _)| *kind == MediaKind::Icon)
            .map(|(_, replaces)| replaces);
        let rows = self.db().game_media(game.id)?;
        let shots = !rows.iter().any(|r| r.kind == MediaKind::Screenshot);
        if game.missing || !due || (cover.is_none() && !shots) {
            return Ok(None);
        }
        let files = self.db().game_files(game.id)?;
        Ok(Some(Wanted {
            system: system.thumbnails_name(),
            dat: dat_names.get(&game.id).cloned(),
            names: names_of(game, &files),
            cover,
            shots,
        }))
    }

    /// Fills the cover and the screenshots the run may write for the games of `target` from
    /// libretro-thumbnails. Downloads through `http` (call it off the main thread). `updated`
    /// counts the games that got a picture, `not_found` those the server has none for
    /// (remembered), `complete` those left alone, `images` the files saved.
    pub(crate) fn fill_from_thumbnails_with(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let games = self.target_games(target)?;
        let mut report = ImageScrapeReport {
            games: u32::try_from(games.len()).unwrap_or(u32::MAX),
            ..ImageScrapeReport::default()
        };
        let now = now_secs();
        let dir = self.data_dir.join(cfg::THUMBNAILS_CACHE_FOLDER);
        let run = Run {
            http,
            thumbs: Thumbnails::new(http, &dir, now),
            fill,
            now,
            indexes: RefCell::new(HashMap::new()),
        };
        self.thumbnails_loop(&run, &games, progress, &mut report)?;
        Ok(report)
    }

    /// The loop over the games; stops on cancel or when the network keeps failing.
    fn thumbnails_loop(
        &self,
        run: &Run<'_>,
        games: &[GameEntry],
        progress: &dyn ScrapeProgress,
        report: &mut ImageScrapeReport,
    ) -> Result<(), CoreError> {
        let lookups = self.db().meta_lookups(ScraperSource::Thumbnails.as_str())?;
        let dat_names = self.db().dat_names()?;
        let mut failures_in_row = 0;
        for (n, game) in games.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                return Ok(());
            }
            match self.thumbnails_wanted(game, &lookups, &dat_names, run)? {
                None => report.complete += 1,
                Some(wanted) => match self.thumbnails_game(run, game, &wanted, report)? {
                    true => failures_in_row = 0,
                    false => failures_in_row += 1,
                },
            }
            if failures_in_row >= cfg::THUMBNAILS_OFFLINE_AFTER {
                report.stopped = Some(ScrapeStop::Offline);
                return Ok(());
            }
            progress.on_game(u32::try_from(n + 1).unwrap_or(u32::MAX), report.games);
        }
        Ok(())
    }

    /// Asks for the images one game wants and saves them. False when the network failed.
    fn thumbnails_game(
        &self,
        run: &Run<'_>,
        game: &GameEntry,
        wanted: &Wanted,
        report: &mut ImageScrapeReport,
    ) -> Result<bool, CoreError> {
        let mut kinds = Vec::new();
        if wanted.cover.is_some() {
            kinds.push(ThumbKind::Boxart);
        }
        if wanted.shots {
            kinds.extend([ThumbKind::Snap, ThumbKind::Title]);
        }
        let mut found = Vec::new();
        for kind in kinds {
            match run.picture(wanted, kind) {
                Ok(Some(picture)) => found.push(picture),
                Ok(None) => {}
                Err(_) => {
                    report.failed += 1;
                    return Ok(false);
                }
            }
        }
        let saved = self.save_thumbnails(run, game, wanted, &found)?;
        let source = ScraperSource::Thumbnails.as_str();
        self.db()
            .record_meta_lookup(game.id, source, !found.is_empty(), run.now)?;
        if found.is_empty() {
            report.not_found += 1;
        } else {
            report.updated += 1;
            report.images += saved;
        }
        Ok(true)
    }

    /// Writes the images found; how many were saved.
    fn save_thumbnails(
        &self,
        run: &Run<'_>,
        game: &GameEntry,
        wanted: &Wanted,
        found: &[Found],
    ) -> Result<u32, CoreError> {
        let mut saved = 0;
        let mut shots = 0;
        for picture in found {
            let kind = picture.kind.media_kind();
            let number = if kind == MediaKind::Screenshot {
                shots += 1;
                shots - 1
            } else {
                0
            };
            let art = ArtFile {
                game,
                kind,
                url: &picture.url,
                number,
                replaces: kind == MediaKind::Icon && wanted.cover == Some(true),
            };
            if self
                .store_art_bytes(THUMBNAILS_ART, &art, &picture.bytes)
                .is_ok()
            {
                saved += 1;
                if kind == MediaKind::Icon {
                    run.fill.wrote(game.id, Field::Cover);
                }
            }
        }
        Ok(saved)
    }
}
