//! Filling the text metadata of games from libretro-database, by the digests of their ROM files.
//!
//! This is one source for the metadata orchestrator: [`Service::fill_from_libretro`] takes the
//! games of a target that have digests (the background hashing makes them), downloads the dat
//! files of the platforms those games are on (only those, and only when the copy on disk is
//! older than the refresh period), and writes what the catalogue knows into the fields that are
//! empty. A field the user edited (an override) is never touched, and neither is one already
//! filled by another source. What was asked is recorded per game: "no match" is remembered and
//! asked again only when the game's files were hashed again or the dat files were refreshed;
//! a platform that could not be downloaded is counted but records nothing.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use zl_config::libretro as cfg;
use zl_db::{GameMeta, LookupRecord, MetaField, MetaOverride, RomHash, ScraperSource};
use zl_meta::{system_of, Index, LibretroDb, LibretroEntry, RomKey};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::scrape::{ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::types::GameEntry;
use crate::Service;

/// The numbers of a run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibretroReport {
    /// Games the run covered.
    pub games: u32,
    /// Games without digests yet, left for after the hashing.
    pub unhashed: u32,
    /// Games already looked up and not worth asking again.
    pub skipped: u32,
    /// Games the catalogue knows.
    pub matched: u32,
    /// Fields written (title, year, developer, publisher, genre).
    pub filled: u32,
    /// Games the catalogue does not know (remembered).
    pub not_found: u32,
    /// Platforms whose files could not be downloaded; their games were not looked up.
    pub failed_platforms: u32,
    /// Why the run ended before the last game.
    pub stopped: Option<ScrapeStop>,
}

/// Seconds since the Unix epoch.
fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The digests of a game's files: each file full, then without its header when it has one.
fn keys_of(rows: &[RomHash]) -> Vec<RomKey> {
    let mut keys = Vec::new();
    for row in rows.iter().filter(|r| r.error.is_none()) {
        let size = u64::try_from(row.size).unwrap_or(0);
        keys.push(RomKey {
            sha1: row.sha1.clone(),
            md5: row.md5.clone(),
            crc32: row.crc32.clone(),
            size,
        });
        if row.header_bytes > 0 {
            keys.push(RomKey {
                sha1: row.hl_sha1.clone(),
                md5: row.hl_md5.clone(),
                crc32: row.hl_crc32.clone(),
                size: size.saturating_sub(u64::try_from(row.header_bytes).unwrap_or(0)),
            });
        }
    }
    keys.retain(|k| k.sha1.is_some() || k.md5.is_some() || k.crc32.is_some());
    keys
}

/// Whether the field is still empty in `value`.
fn empty(value: &Option<String>) -> bool {
    value.as_deref().is_none_or(|v| v.trim().is_empty())
}

/// Writes `new` into `slot` when it is empty and the user did not override `field`; true when it
/// wrote.
fn fill(
    slot: &mut Option<String>,
    new: &Option<String>,
    field: MetaField,
    overrides: &[MetaOverride],
) -> bool {
    let protected = overrides.iter().any(|o| o.field == field);
    match new {
        Some(value) if empty(slot) && !protected => {
            *slot = Some(value.clone());
            true
        }
        _ => false,
    }
}

/// The metadata of a game with `entry`'s values added to its empty, unprotected fields, and how
/// many fields that took.
fn merged(
    mut meta: GameMeta,
    entry: &LibretroEntry,
    overrides: &[MetaOverride],
) -> (GameMeta, u32) {
    let title = Some(entry.title.clone());
    let filled = [
        fill(&mut meta.title, &title, MetaField::Title, overrides),
        fill(
            &mut meta.release_date,
            &entry.year,
            MetaField::ReleaseDate,
            overrides,
        ),
        fill(
            &mut meta.developer,
            &entry.developer,
            MetaField::Developer,
            overrides,
        ),
        fill(
            &mut meta.publisher,
            &entry.publisher,
            MetaField::Publisher,
            overrides,
        ),
        fill(&mut meta.genres, &entry.genre, MetaField::Genres, overrides),
    ];
    (meta, filled.iter().filter(|f| **f).count() as u32)
}

/// Whether a game with this earlier answer, and files last hashed at `hashed_at`, is left alone.
/// A "no match" is asked again once the dat files are newer than the answer.
fn settled(record: Option<&LookupRecord>, hashed_at: i64, dats_at: Option<i64>) -> bool {
    let Some(record) = record else {
        return false;
    };
    let current = record.checked_at >= hashed_at;
    current && (record.matched || dats_at.is_none_or(|at| record.checked_at >= at))
}

/// What a run shares across its platforms.
struct Run<'a> {
    /// The catalogue.
    source: LibretroDb<'a>,
    /// Progress and cancel.
    progress: &'a dyn ScrapeProgress,
    /// The time of the run, Unix seconds.
    now: i64,
}

impl Service {
    /// Fills the empty text fields of the games of `target` from libretro-database (see the
    /// module). Downloads dat files through `http`, so call it off the main thread; the database
    /// is never locked while the network is used.
    pub fn fill_from_libretro(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
    ) -> Result<LibretroReport, CoreError> {
        self.fill_from_libretro_at(target, http, progress, now_secs())
    }

    /// [`Service::fill_from_libretro`] at a given time, Unix seconds.
    pub fn fill_from_libretro_at(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        now: i64,
    ) -> Result<LibretroReport, CoreError> {
        let games = self.target_games(target)?;
        let mut report = LibretroReport {
            games: games.len() as u32,
            ..LibretroReport::default()
        };
        let mut by_platform: BTreeMap<String, Vec<GameEntry>> = BTreeMap::new();
        for game in games {
            by_platform
                .entry(self.canonical_id(&game.platform_id))
                .or_default()
                .push(game);
        }
        let dir = self.data_dir.join(cfg::LIBRETRO_CACHE_FOLDER);
        let run = Run {
            source: LibretroDb::new(http, &dir, now),
            progress,
            now,
        };
        let mut done = 0;
        for (platform, games) in &by_platform {
            if system_of(platform).is_none() {
                done += games.len() as u32;
                continue;
            }
            if !self.run_platform(&run, platform, games, &mut report)? {
                report.stopped = Some(ScrapeStop::Cancelled);
                break;
            }
            done += games.len() as u32;
            progress.on_game(done, report.games);
        }
        Ok(report)
    }

    /// One platform's games. False when the user cancelled.
    fn run_platform(
        &self,
        run: &Run<'_>,
        platform: &str,
        games: &[GameEntry],
        report: &mut LibretroReport,
    ) -> Result<bool, CoreError> {
        let lookups = self.db().meta_lookups(ScraperSource::LibretroDb.as_str())?;
        let mut work = Vec::new();
        for game in games {
            let rows = self.db().game_hashes(game.id)?;
            let keys = keys_of(&rows);
            let hashed_at = rows.iter().map(|r| r.hashed_at).max().unwrap_or(0);
            if keys.is_empty() {
                report.unhashed += 1;
            } else if lookups.get(&game.id).is_some_and(|r| r.matched)
                && settled(lookups.get(&game.id), hashed_at, None)
            {
                report.skipped += 1;
            } else {
                work.push((game.id, keys, hashed_at));
            }
        }
        if work.is_empty() {
            return Ok(true);
        }
        let index = match run.source.index_for(platform) {
            Ok(Some(index)) => index,
            Ok(None) => return Ok(true),
            Err(_) => {
                report.failed_platforms += 1;
                return Ok(true);
            }
        };
        for (game_id, keys, hashed_at) in work {
            if run.progress.is_cancelled() {
                return Ok(false);
            }
            if settled(lookups.get(&game_id), hashed_at, Some(index.fetched_at)) {
                report.skipped += 1;
                continue;
            }
            self.look_up(game_id, &keys, &index, run.now, report)?;
        }
        Ok(true)
    }

    /// Looks one game up in `index` and stores the answer.
    fn look_up(
        &self,
        game_id: i64,
        keys: &[RomKey],
        index: &Index,
        now: i64,
        report: &mut LibretroReport,
    ) -> Result<(), CoreError> {
        let source = ScraperSource::LibretroDb;
        let Some(entry) = index.find(keys) else {
            report.not_found += 1;
            self.db()
                .record_meta_lookup(game_id, source.as_str(), false, now)?;
            return Ok(());
        };
        let db = self.db();
        let overrides = db.meta_overrides(game_id)?;
        let current = db.raw_game_meta(game_id)?.unwrap_or(GameMeta {
            game_id,
            source: source.as_str().to_string(),
            ..GameMeta::default()
        });
        let (meta, filled) = merged(current, entry, &overrides);
        if filled > 0 {
            db.save_game_meta(&meta, false)?;
        }
        db.record_meta_lookup(game_id, source.as_str(), true, now)?;
        report.matched += 1;
        report.filled += filled;
        Ok(())
    }
}
