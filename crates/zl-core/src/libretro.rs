//! Filling the text metadata of games from libretro-database, by the digests of their ROM files.
//!
//! This is one source for the metadata orchestrator: [`Service::fill_from_libretro`] takes the
//! games of a target that have digests (the background hashing makes them), downloads the dat
//! files of the platforms those games are on (only those, and only when the copy on disk is
//! older than the refresh period), and writes what the catalogue knows into the fields the run's
//! policy allows (by default the empty ones; see `crate::fill`). A field the user edited (an
//! override) is never touched, and neither is one a source of higher priority wrote in the run. What was asked is recorded per game: "no match" is remembered and
//! asked again only when the game's files were hashed again or the dat files were refreshed;
//! a platform that could not be downloaded is counted but records nothing.
//!
//! A game no digest matches is looked for by the name of its file or folder (the discs' names for
//! a multi-disc game); only an unambiguous name counts, and it fills the same fields under the
//! same policy as a digest match. `by_name` counts those.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use zl_config::libretro as cfg;
use zl_db::{GameKind, LookupRecord, RomHash, ScraperSource};
use zl_meta::{system_of, FillPolicy, Index, LibretroDb, LibretroEntry, NameMatch, RomKey};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::fill::{Fill, TextValues};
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
    /// Games the catalogue knows (by digest or by name).
    pub matched: u32,
    /// Of those, the games no digest matched and the name of the file did.
    pub by_name: u32,
    /// Games left without a match because several catalogue entries fit their name equally.
    pub ambiguous: u32,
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
pub(crate) fn now_secs() -> i64 {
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

/// The names a game is looked up by, best first: for a multi-disc game the names of its disc
/// files (so `(Disc 1)` picks the disc entry), then always its title (the file or folder name,
/// the playlist's for an `.m3u`), all without extension.
pub(crate) fn names_of(game: &GameEntry, files: &[zl_db::GameFile]) -> Vec<String> {
    let mut names = Vec::new();
    if game.kind == GameKind::Multidisc {
        names.extend(files.iter().filter_map(|f| {
            let stem = std::path::Path::new(&f.path).file_stem()?;
            Some(stem.to_string_lossy().into_owned())
        }));
    }
    names.push(game.title.clone());
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| seen.insert(n.clone()));
    names
}

/// What the catalogue knows of a game, as text values.
fn values_of(entry: &LibretroEntry) -> TextValues {
    TextValues {
        title: Some(entry.title.clone()),
        release_date: entry.year.clone(),
        developer: entry.developer.clone(),
        publisher: entry.publisher.clone(),
        genres: entry.genre.clone(),
        ..TextValues::default()
    }
}

/// Whether a game with this earlier answer, and files last hashed at `hashed_at`, is left alone.
/// A "no match" is asked again once the dat files are newer than the answer, once the matching
/// logic changed after the answer was given, and in a run that `retry`s no-matches.
pub(crate) fn settled(
    record: Option<&LookupRecord>,
    hashed_at: i64,
    dats_at: Option<i64>,
    retry: bool,
) -> bool {
    let Some(record) = record else {
        return false;
    };
    let current = record.checked_at >= hashed_at;
    let unmatched_ok = !retry
        && record.checked_at >= cfg::LIBRETRO_MATCHER_CHANGED_AT
        && dats_at.is_none_or(|at| record.checked_at >= at);
    current && (record.matched || unmatched_ok)
}

/// What a run shares across its platforms.
struct Run<'a> {
    /// The catalogue.
    source: LibretroDb<'a>,
    /// Progress and cancel.
    progress: &'a dyn ScrapeProgress,
    /// The time of the run, Unix seconds.
    now: i64,
    /// The policy of the run and what it wrote so far.
    fill: &'a Fill,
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
        let fill = Fill::new(FillPolicy::missing_only());
        self.fill_from_libretro_with(target, http, progress, now, &fill)
    }

    /// [`Service::fill_from_libretro_at`] under the policy of `fill`.
    pub(crate) fn fill_from_libretro_with(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        now: i64,
        fill: &Fill,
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
            fill,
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
        let dat_names = self.db().dat_names()?;
        let mut work = Vec::new();
        for game in games {
            let rows = self.db().game_hashes(game.id)?;
            let keys = keys_of(&rows);
            let hashed_at = rows.iter().map(|r| r.hashed_at).max().unwrap_or(0);
            if keys.is_empty() {
                report.unhashed += 1;
            } else if !run.fill.asks_again()
                && lookups.get(&game.id).is_some_and(|r| r.matched)
                && dat_names.contains_key(&game.id)
                && settled(lookups.get(&game.id), hashed_at, None, false)
            {
                report.skipped += 1;
            } else {
                let names = names_of(game, &self.db().game_files(game.id)?);
                work.push((game.id, keys, names, hashed_at));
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
        for (game_id, keys, names, hashed_at) in work {
            if run.progress.is_cancelled() {
                return Ok(false);
            }
            let known = settled(
                lookups.get(&game_id),
                hashed_at,
                Some(index.fetched_at),
                run.fill.retries_unmatched(),
            );
            // A match made before the catalogue name was kept is looked up once more.
            let named = dat_names.contains_key(&game_id)
                || !lookups.get(&game_id).is_some_and(|r| r.matched);
            if known && named {
                report.skipped += 1;
                continue;
            }
            self.look_up(game_id, (&keys, &names), &index, run, report)?;
        }
        Ok(true)
    }

    /// Looks one game up in `index` and stores the answer.
    fn look_up(
        &self,
        game_id: i64,
        (keys, names): (&[RomKey], &[String]),
        index: &Index,
        run: &Run<'_>,
        report: &mut LibretroReport,
    ) -> Result<(), CoreError> {
        let source = ScraperSource::LibretroDb;
        let by_digest = index.find(keys);
        let entry = match by_digest {
            Some(entry) => Some(entry),
            None => match index.find_by_names(names) {
                NameMatch::Found(entry) => {
                    report.by_name += 1;
                    Some(entry)
                }
                NameMatch::Ambiguous => {
                    report.ambiguous += 1;
                    None
                }
                NameMatch::NotFound => None,
            },
        };
        let Some(entry) = entry else {
            report.not_found += 1;
            self.db()
                .record_meta_lookup(game_id, source.as_str(), false, run.now)?;
            return Ok(());
        };
        // The catalogue name also names the game's images (libretro-thumbnails), whatever the
        // policy lets the text fields take.
        self.db().set_dat_name(game_id, &entry.title)?;
        let filled = self.apply_text(game_id, source, &values_of(entry), run.fill)?;
        self.db()
            .record_meta_lookup(game_id, source.as_str(), true, run.now)?;
        report.matched += 1;
        report.filled += filled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup answer made at `at`.
    fn record(matched: bool, at: i64) -> LookupRecord {
        LookupRecord {
            matched,
            checked_at: at,
        }
    }

    /// A "no match" given before the matching logic changed is asked again; a later one, and a
    /// match, are left alone; a retrying run asks again regardless, but never for a match.
    #[test]
    fn stale_and_retried_no_matches() {
        let at = cfg::LIBRETRO_MATCHER_CHANGED_AT;
        let old = record(false, at - 1);
        let fresh = record(false, at + 1);
        assert!(!settled(Some(&old), 0, Some(0), false));
        assert!(settled(Some(&fresh), 0, Some(0), false));
        assert!(!settled(Some(&fresh), 0, Some(0), true));
        assert!(!settled(Some(&fresh), 0, Some(at + 2), false), "newer dats");
        assert!(settled(Some(&record(true, at - 1)), 0, Some(0), true));
        assert!(!settled(None, 0, Some(0), false));
    }
}
