//! Text of Wii, GameCube, Wii U, DS, 3DS and PlayStation 3 games from GameTDB, without an
//! account: one source of the metadata orchestrator.
//!
//! The game id is read from the file itself (`zl_meta::game_id_in`: the header of a disc or a
//! cartridge, also inside the RVZ, WIA, GCZ, WBFS and CISO containers; the `PARAM.SFO` of a
//! PlayStation 3 game; the `meta.xml` of an installed Wii U title), a PlayStation 3 serial also
//! from the file name. A game whose file carries no id is looked for by its name, and only an
//! unambiguous name counts. The dump of a platform is downloaded only when the library has games
//! of it that can still be filled, kept as a compact index and refreshed every few weeks. The
//! texts come in Italian when the dump has them, then the app's language, then English. What is
//! written follows the run's policy (`crate::fill`); the answer is remembered per game, and a
//! "no match" is asked again only when the dump was refreshed. The network is never used while
//! the database is locked.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use zl_config::gametdb as cfg;
use zl_db::ScraperSource;
use zl_meta::{
    game_id_in, language_order, meta_xml_id, name_serial, sfo_serial, Field, GameTdbCache,
    GameTdbDump, GameTdbEntry, GameTdbIndex,
};
use zl_net::HttpClient;

use crate::error::CoreError;
use crate::fill::{Fill, TextValues};
use crate::libretro::now_secs;
use crate::scrape::{ImageScrapeReport, ScrapeProgress, ScrapeStop, ScrapeTarget};
use crate::types::GameEntry;
use crate::Service;

/// The text fields GameTDB can fill.
const TEXT_FIELDS: [Field; 7] = [
    Field::Title,
    Field::Description,
    Field::ReleaseDate,
    Field::Developer,
    Field::Publisher,
    Field::Genres,
    Field::Players,
];

/// Extensions of files that are archives: their content is not read for an id.
const ARCHIVES: [&str; 3] = ["zip", "7z", "rar"];

/// What a run shares across its games.
struct Run<'a> {
    /// The time of the run, Unix seconds.
    now: i64,
    /// The policy of the run and what it wrote so far.
    fill: &'a Fill,
    /// The languages of the texts, best first.
    langs: Vec<String>,
}

/// The text a GameTDB entry gives for a game.
fn values_of(entry: &GameTdbEntry, langs: &[String]) -> TextValues {
    TextValues {
        title: entry.title_in(langs),
        description: entry.synopsis_in(langs),
        release_date: entry.release_date(),
        developer: entry.developer.clone(),
        publisher: entry.publisher.clone(),
        genres: entry.genre_text(),
        players: entry.players.map(u32::from),
        ..TextValues::default()
    }
}

/// The lower-case extension of a path.
fn extension(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// The last component of a path.
fn file_name(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .to_string()
}

/// The game id a file carries, `None` when it carries none this source reads.
fn id_in_file(dump: GameTdbDump, path: &str) -> Option<String> {
    let name = file_name(path);
    if ARCHIVES.contains(&extension(path).as_str()) {
        return None;
    }
    if name.eq_ignore_ascii_case("param.sfo") {
        return sfo_serial(&std::fs::read(path).ok()?);
    }
    if name.eq_ignore_ascii_case("meta.xml") {
        return meta_xml_id(&std::fs::read_to_string(path).ok()?);
    }
    let mut file = File::open(path).ok()?;
    game_id_in(dump, &mut file)
}

impl Service {
    /// The id of a game on `dump`: from the first of its files that carries one, else, for the
    /// PlayStation 3, the serial in the name of a file or of the game.
    fn gametdb_id(&self, dump: GameTdbDump, game: &GameEntry) -> Result<Option<String>, CoreError> {
        let files = self.db().game_files(game.id)?;
        if let Some(id) = files.iter().find_map(|f| id_in_file(dump, &f.path)) {
            return Ok(Some(id));
        }
        if dump != GameTdbDump::Ps3 {
            return Ok(None);
        }
        let named = files.iter().map(|f| file_name(&f.path));
        Ok(named
            .chain(std::iter::once(game.title.clone()))
            .find_map(|n| name_serial(&n)))
    }

    /// The games of `target` on a platform GameTDB has a dump for, by dump.
    fn gametdb_games(
        &self,
        target: &ScrapeTarget,
    ) -> Result<BTreeMap<GameTdbDump, Vec<GameEntry>>, CoreError> {
        let mut by_dump: BTreeMap<GameTdbDump, Vec<GameEntry>> = BTreeMap::new();
        for game in self.target_games(target)? {
            if let Some(dump) = GameTdbDump::of_platform(&self.canonical_id(&game.platform_id)) {
                by_dump.entry(dump).or_default().push(game);
            }
        }
        Ok(by_dump)
    }

    /// Fills the text fields of the games of `target` from GameTDB under the policy of `fill`.
    /// Downloads the dumps it needs through `http` (call it off the main thread). `updated`
    /// counts the games it knew, `complete` those left alone, `failed` those whose dump could not
    /// be had.
    pub(crate) fn fill_from_gametdb_with(
        &self,
        target: &ScrapeTarget,
        http: &dyn HttpClient,
        progress: &dyn ScrapeProgress,
        fill: &Fill,
    ) -> Result<ImageScrapeReport, CoreError> {
        let by_dump = self.gametdb_games(target)?;
        let mut report = ImageScrapeReport {
            games: by_dump
                .values()
                .map(|g| u32::try_from(g.len()).unwrap_or(0))
                .sum(),
            ..ImageScrapeReport::default()
        };
        let now = now_secs();
        let dir = self.data_dir.join(cfg::GAMETDB_CACHE_FOLDER);
        let cache = GameTdbCache::new(http, &dir, now);
        let run = Run {
            now,
            fill,
            langs: language_order(Some(&self.metadata_language())),
        };
        for (dump, games) in &by_dump {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                break;
            }
            self.gametdb_dump(&run, (&cache, *dump), games, progress, &mut report)?;
            if report.stopped.is_some() {
                break;
            }
        }
        Ok(report)
    }

    /// The games of one dump: those still to ask first, then the dump (downloaded only when there
    /// are some), then each game.
    fn gametdb_dump(
        &self,
        run: &Run<'_>,
        (cache, dump): (&GameTdbCache<'_>, GameTdbDump),
        games: &[GameEntry],
        progress: &dyn ScrapeProgress,
        report: &mut ImageScrapeReport,
    ) -> Result<(), CoreError> {
        let lookups = self.db().meta_lookups(ScraperSource::GameTdb.as_str())?;
        let refreshed = cache.fetched_at(dump);
        let mut pending = Vec::new();
        for game in games {
            let known = lookups.get(&game.id).is_some_and(|r| {
                !run.fill.retries_unmatched()
                    && (r.matched || refreshed.is_some_and(|at| r.checked_at >= at))
            });
            let wanted = !game.missing && self.text_wanted(game.id, &TEXT_FIELDS, run.fill)?;
            if known || !wanted {
                report.complete += 1;
            } else {
                pending.push(game);
            }
        }
        if pending.is_empty() {
            return Ok(());
        }
        let index = match cache.index_for(dump) {
            Ok(index) => index,
            Err(e) => {
                report.failed += u32::try_from(pending.len()).unwrap_or(0);
                // A dump the site does not have only spares its own games; a network that
                // fails ends the run.
                if !matches!(e, zl_meta::MetaError::NotFound) {
                    report.stopped = Some(ScrapeStop::Offline);
                }
                return Ok(());
            }
        };
        for (n, game) in pending.iter().enumerate() {
            if progress.is_cancelled() {
                report.stopped = Some(ScrapeStop::Cancelled);
                return Ok(());
            }
            self.gametdb_game(run, dump, &index, game, report)?;
            progress.on_game(u32::try_from(n + 1).unwrap_or(u32::MAX), report.games);
        }
        Ok(())
    }

    /// Looks one game up and saves what it gives.
    fn gametdb_game(
        &self,
        run: &Run<'_>,
        dump: GameTdbDump,
        index: &GameTdbIndex,
        game: &GameEntry,
        report: &mut ImageScrapeReport,
    ) -> Result<(), CoreError> {
        let id = self.gametdb_id(dump, game)?;
        let mut names = vec![game.display_title.clone()];
        if game.title != game.display_title {
            names.push(game.title.clone());
        }
        let Ok(found) = index.find(id.as_deref(), &names) else {
            report.failed += 1;
            return Ok(());
        };
        let source = ScraperSource::GameTdb;
        self.db()
            .record_meta_lookup(game.id, source.as_str(), found.is_some(), run.now)?;
        match found {
            Some(entry) => {
                self.apply_text(game.id, source, &values_of(&entry, &run.langs), run.fill)?;
                report.updated += 1;
            }
            None => report.not_found += 1,
        }
        Ok(())
    }
}
