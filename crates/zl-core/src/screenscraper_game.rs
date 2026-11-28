//! One game against ScreenScraper: what to ask with (the digests of its files, its file name, its
//! system), what to write from the answer (the text fields and the art the run's policy allows),
//! and what to remember.
//!
//! A game is asked once: the answer is recorded and not repeated until the files are hashed
//! again, or the run asks again (the user's force mode). A game that has nothing the policy lets
//! this source write is not asked at all, so the daily quota is spent only where it can fill
//! something. Art that cannot be downloaded is skipped; a refusal or the quota ends the run.

use std::path::{Path, PathBuf};
use std::time::Duration;

use zl_config::screenscraper as cfg;
use zl_db::{MediaKind, MediaSource, NewMedia, RomHash, ScraperSource};
use zl_meta::{screenscraper_system, Field, MetaError, ScreenScraperGame, ScreenScraperQuery};

use crate::fill::TextValues;
use crate::libretro::settled;
use crate::scrape::{art_field, extension_of};
use crate::screenscraper::{GameOutcome, GameResult, Run};
use crate::types::GameEntry;
use crate::Service;

/// The text fields ScreenScraper can fill.
const TEXT_FIELDS: [Field; 8] = [
    Field::Title,
    Field::Description,
    Field::ReleaseDate,
    Field::Developer,
    Field::Publisher,
    Field::Genres,
    Field::Players,
    Field::Rating,
];

/// A request with its values owned, so it can be built from database rows.
struct Ask {
    /// System of the platform.
    system_id: Option<u32>,
    /// CRC32.
    crc32: Option<String>,
    /// MD5.
    md5: Option<String>,
    /// SHA1.
    sha1: Option<String>,
    /// Size of the content.
    size: Option<u64>,
    /// File name.
    file_name: String,
}

impl Ask {
    /// The borrowed form the client takes.
    fn query(&self) -> ScreenScraperQuery<'_> {
        ScreenScraperQuery {
            system_id: self.system_id,
            crc32: self.crc32.as_deref(),
            md5: self.md5.as_deref(),
            sha1: self.sha1.as_deref(),
            size: self.size,
            file_name: &self.file_name,
        }
    }
}

/// The last component of a path, as text.
fn base_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// One picture to download for a game.
struct Picture<'a> {
    /// What it shows.
    kind: MediaKind,
    /// Where it is.
    url: &'a str,
    /// Its place among the pictures of the kind (0 for the first).
    number: usize,
    /// Whether it replaces the unprotected files of its kind.
    replaces: bool,
}

/// The text a ScreenScraper game gives.
fn values_of(game: &ScreenScraperGame) -> TextValues {
    TextValues {
        title: game.title.clone(),
        description: game.description.clone(),
        release_date: game.release_date.clone(),
        developer: game.developer.clone(),
        publisher: game.publisher.clone(),
        genres: game.genres.clone(),
        players: game.players,
        rating: game.rating,
    }
}

/// The requests for the files of a game: the whole file, then (for a file with a header) the
/// content without it, which is how No-Intro style catalogues list such ROMs.
fn asks_for(row: &RomHash, system_id: Option<u32>) -> Vec<Ask> {
    let name = if row.entry.is_empty() {
        base_name(&row.file_path)
    } else {
        base_name(&row.entry)
    };
    let size = u64::try_from(row.size).unwrap_or(0);
    let mut asks = vec![Ask {
        system_id,
        crc32: row.crc32.clone(),
        md5: row.md5.clone(),
        sha1: row.sha1.clone(),
        size: Some(size),
        file_name: name.clone(),
    }];
    let header = u64::try_from(row.header_bytes).unwrap_or(0);
    if header > 0 && (row.hl_sha1.is_some() || row.hl_md5.is_some() || row.hl_crc32.is_some()) {
        asks.push(Ask {
            system_id,
            crc32: row.hl_crc32.clone(),
            md5: row.hl_md5.clone(),
            sha1: row.hl_sha1.clone(),
            size: Some(size.saturating_sub(header)),
            file_name: name,
        });
    }
    asks
}

/// The code of a database failure inside a source.
fn database(_: impl std::fmt::Debug) -> MetaError {
    MetaError::Parse("database".into())
}

impl Service {
    /// Asks ScreenScraper about one game and saves what the run may write.
    pub(crate) fn screenscraper_game(
        &self,
        run: &Run<'_>,
        game: &GameEntry,
    ) -> Result<GameOutcome, MetaError> {
        let skipped = GameOutcome {
            result: GameResult::Skipped,
            quota: None,
        };
        let rows = self.db().game_hashes(game.id).map_err(database)?;
        let hashed_at = rows.iter().map(|r| r.hashed_at).max().unwrap_or(0);
        let record = run.lookups.get(&game.id);
        // A no-match is not asked again by a manual run: the account has a daily quota.
        if settled(record, hashed_at, None, false) && !run.fill.asks_again() {
            return Ok(skipped);
        }
        let art = self.wanted_art(game.id, run.fill).map_err(database)?;
        let shots = self.wants_screenshots(game.id)?;
        let text = self.text_wanted(game.id, &TEXT_FIELDS, run.fill);
        if art.is_empty() && !shots && !text.map_err(database)? {
            return Ok(skipped);
        }
        let asks = self.asks_of(game, &rows)?;
        if asks.is_empty() {
            return Ok(skipped);
        }
        let (found, quota) = look_up(run, &asks)?;
        let result = match found {
            Some(found) => {
                self.save_answer(run, game, &found, &art, shots)?;
                GameResult::Matched
            }
            None => GameResult::NotFound,
        };
        let matched = matches!(result, GameResult::Matched);
        let source = ScraperSource::ScreenScraper.as_str();
        let recorded = self
            .db()
            .record_meta_lookup(game.id, source, matched, run.now);
        recorded.map_err(database)?;
        Ok(GameOutcome { result, quota })
    }

    /// The requests to make for a game: from its digests when it has them, else from its file
    /// name when the platform is a known system (a name alone, without a system, matches too
    /// loosely to be worth a request).
    fn asks_of(&self, game: &GameEntry, rows: &[RomHash]) -> Result<Vec<Ask>, MetaError> {
        let system_id = screenscraper_system(&self.canonical_id(&game.platform_id));
        if let Some(row) = rows.iter().find(|r| r.error.is_none()) {
            return Ok(asks_for(row, system_id));
        }
        let files = self.db().game_files(game.id).map_err(database)?;
        let (Some(file), Some(_)) = (files.first(), system_id) else {
            return Ok(Vec::new());
        };
        Ok(vec![Ask {
            system_id,
            crc32: None,
            md5: None,
            sha1: None,
            size: u64::try_from(file.size).ok(),
            file_name: base_name(&file.path),
        }])
    }

    /// Whether the game has no screenshot yet (ScreenScraper's are added only to an empty set).
    fn wants_screenshots(&self, game_id: i64) -> Result<bool, MetaError> {
        let rows = self.db().game_media(game_id).map_err(database)?;
        Ok(!rows.iter().any(|r| r.kind == MediaKind::Screenshot))
    }

    /// Writes the text and the media of an answer.
    fn save_answer(
        &self,
        run: &Run<'_>,
        game: &GameEntry,
        found: &ScreenScraperGame,
        art: &[(MediaKind, bool)],
        shots: bool,
    ) -> Result<(), MetaError> {
        let source = ScraperSource::ScreenScraper;
        self.apply_text(game.id, source, &values_of(found), run.fill)
            .map_err(database)?;
        for (kind, replaces) in art {
            let url = match kind {
                MediaKind::Hero => &found.hero,
                MediaKind::Logo => &found.logo,
                _ => &found.cover,
            };
            if let Some(url) = url {
                if self.save_media(
                    run,
                    game,
                    &Picture {
                        kind: *kind,
                        url,
                        number: 0,
                        replaces: *replaces,
                    },
                )? {
                    run.fill.wrote(game.id, art_field(*kind));
                }
            }
        }
        if shots {
            for (n, url) in found
                .screenshots
                .iter()
                .take(cfg::MAX_SCREENSHOTS)
                .enumerate()
            {
                self.save_media(
                    run,
                    game,
                    &Picture {
                        kind: MediaKind::Screenshot,
                        url,
                        number: n,
                        replaces: false,
                    },
                )?;
            }
        }
        Ok(())
    }

    /// Downloads one picture and records it. A picture that cannot be had is skipped (false);
    /// a refused account or a used-up quota is an error that ends the run.
    fn save_media(
        &self,
        run: &Run<'_>,
        game: &GameEntry,
        picture: &Picture<'_>,
    ) -> Result<bool, MetaError> {
        let Picture {
            kind,
            url,
            number,
            replaces,
        } = *picture;
        let bytes = match run.client.download(url) {
            Ok(bytes) if !bytes.is_empty() => bytes,
            Err(
                e @ (MetaError::AuthRequired { .. }
                | MetaError::QuotaExceeded { .. }
                | MetaError::Unavailable { .. }),
            ) => return Err(e),
            _ => return Ok(false),
        };
        let path = self.media_path(game, kind, number, url);
        let written = path
            .parent()
            .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
            && std::fs::write(&path, &bytes).is_ok();
        if !written {
            return Ok(false);
        }
        let row = NewMedia {
            game_id: game.id,
            kind,
            path: path.to_string_lossy().into_owned(),
            source: MediaSource::ScreenScraper,
            edit: None,
        };
        let db = self.db();
        db.add_media(&row).map_err(database)?;
        if replaces {
            db.drop_media_except(game.id, kind, MediaSource::ScreenScraper)
                .map_err(database)?;
        }
        Ok(true)
    }

    /// Where the file of one picture goes.
    fn media_path(&self, game: &GameEntry, kind: MediaKind, number: usize, url: &str) -> PathBuf {
        let name = if number == 0 {
            format!("{}.{}", game.id, extension_of(url))
        } else {
            format!("{}_{number}.{}", game.id, extension_of(url))
        };
        self.data_dir
            .join(cfg::MEDIA_FOLDER)
            .join(&game.platform_id)
            .join(kind.as_str())
            .join(name)
    }
}

/// Asks with each request in turn until one finds the game; the limits of the last answer.
fn look_up(
    run: &Run<'_>,
    asks: &[Ask],
) -> Result<
    (
        Option<ScreenScraperGame>,
        Option<zl_meta::ScreenScraperQuota>,
    ),
    MetaError,
> {
    let mut quota = None;
    for (n, ask) in asks.iter().enumerate() {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(cfg::PAUSE_MS));
        }
        let answer = run.client.lookup(&ask.query())?;
        quota = answer.quota.or(quota);
        if answer.game.is_some() {
            return Ok((answer.game, quota));
        }
    }
    Ok((None, quota))
}
