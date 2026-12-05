//! The metadata orchestrator over ES-DE gamelists, libretro-database and SteamGridDB served by a
//! mock transport: priority order, the three modes, protected fields, the unmetered rule and the
//! automatic triggers.

use std::error::Error;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use zl_core::{
    MetaReport, MetaTrigger, ScrapeProgress, ScrapeTarget, Service, SourceReport, SourceState,
    SourceStatus,
};
use zl_db::{MediaKind, MetaField, ScrapeMode, ScraperSource};
use zl_library::NoProgress;
use zl_meta::sources::libretro::cache::dat_url;
use zl_meta::Field;
use zl_net::{HttpClient, HttpError, HttpResponse, MockHttpClient};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// A key of a plausible shape.
const KEY: &str = "0123456789abcdef0123456789abcdef";

/// Never cancels, and remembers which sources it was told about.
#[derive(Default)]
struct Go {
    /// The sources announced, in order of their first event.
    seen: std::sync::Mutex<Vec<ScraperSource>>,
}

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
    fn on_source_progress(&self, source: ScraperSource, _: u32, _: u32, _: SourceState) {
        if let Ok(mut seen) = self.seen.lock() {
            if !seen.contains(&source) {
                seen.push(source);
            }
        }
    }
}

/// Two Game Boy games (Quest, Blocks), scanned and hashed, with an ES-DE gamelist that knows
/// both: `dev_a` and `desc` are what it says.
fn library(dir: &Path, desc: &str, dev: &str) -> Result<Service, Box<dyn Error>> {
    let gb = dir.join("roms/gb");
    std::fs::create_dir_all(&gb)?;
    std::fs::write(gb.join("Quest.gb"), b"quest-rom-bytes")?;
    std::fs::write(gb.join("Blocks.gb"), b"blocks-rom-bytes")?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    svc.hash_pending(None)?;
    svc.set_media_sources(None, Some(&dir.join("ES-DE").to_string_lossy()))?;
    write_gamelist(dir, desc, dev)?;
    Ok(svc)
}

/// Writes the ES-DE gamelist of the Game Boy with this description and developer for Quest.
fn write_gamelist(dir: &Path, desc: &str, dev: &str) -> Res {
    let lists = dir.join("ES-DE/gamelists/gb");
    std::fs::create_dir_all(&lists)?;
    std::fs::write(
        lists.join("gamelist.xml"),
        format!(
            "<gameList><game><path>./Quest.gb</path><desc>{desc}</desc><developer>{dev}</developer></game>\
             <game><path>./Blocks.gb</path><developer>ES Dev B</developer></game></gameList>"
        ),
    )?;
    Ok(())
}

/// The id of the game whose title starts with `name`.
fn id_of(svc: &Service, name: &str) -> Result<i64, Box<dyn Error>> {
    let games = svc.games(None)?;
    Ok(games
        .iter()
        .find(|g| g.title.starts_with(name))
        .ok_or("game")?
        .id)
}

/// A catalogue that knows both games: developers "Dev A" and "Dev B", genres "RPG" and "Party".
fn catalogue(svc: &Service) -> Result<MockHttpClient, Box<dyn Error>> {
    let digest = |name| -> Result<(String, String), Box<dyn Error>> {
        let row = &svc.game_hashes(id_of(svc, name)?)?[0];
        Ok((
            row.sha1.clone().ok_or("sha1")?,
            row.crc32.clone().ok_or("crc")?,
        ))
    };
    let ((quest, quest_crc), (blocks, blocks_crc)) = (digest("Quest")?, digest("Blocks")?);
    let games = format!(
        "clrmamepro (\n\tname \"Nintendo - Game Boy\"\n)\n\
         game (\n\tname \"Quest (USA)\"\n\trom ( name \"q.gb\" size 15 crc {quest_crc} sha1 {quest} )\n)\n\
         game (\n\tname \"Blocks (USA)\"\n\trom ( name \"b.gb\" size 16 crc {blocks_crc} sha1 {blocks} )\n)\n"
    );
    let field = |key: &str, a: &str, b: &str| {
        format!(
            "game (\n\t{key} \"{a}\"\n\trom ( crc {quest_crc} )\n)\n\
             game (\n\t{key} \"{b}\"\n\trom ( crc {blocks_crc} )\n)\n"
        )
    };
    let http = MockHttpClient::new();
    http.register(&dat_url("metadat/no-intro/Nintendo - Game Boy"), &games);
    http.register(
        &dat_url("metadat/developer/Nintendo - Game Boy"),
        &field("developer", "Dev A", "Dev B"),
    );
    http.register(
        &dat_url("metadat/genre/Nintendo - Game Boy"),
        &field("genre", "RPG", "Party"),
    );
    for key in ["publisher", "releaseyear"] {
        let url = dat_url(&format!("metadat/{key}/Nintendo - Game Boy"));
        http.register_status(&url, 404, "");
    }
    Ok(http)
}

/// The report of one source.
fn of(report: &MetaReport, source: ScraperSource) -> Result<&SourceReport, Box<dyn Error>> {
    Ok(report
        .sources
        .iter()
        .find(|s| s.source == source)
        .ok_or("source missing from the report")?)
}

/// Saves the config with this mode, fields and sources switched off.
fn configure(svc: &Service, mode: ScrapeMode, chosen: &[Field], off: &[ScraperSource]) -> Res {
    let mut config = svc.scraper_config()?;
    config.mode = mode;
    config.chosen_fields = chosen.to_vec();
    config.disabled_sources = off.to_vec();
    svc.set_scraper_config(&config)?;
    Ok(())
}

/// The user's run on the whole library.
fn run_now(
    svc: &Service,
    http: &MockHttpClient,
    unmetered: bool,
) -> Result<MetaReport, Box<dyn Error>> {
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    Ok(svc.run_metadata(&trigger, unmetered, http, &Go::default())?)
}

/// The first source with a value fills the field: ES-DE (first by default) gives the developer,
/// libretro the genre it alone has; with the order reversed libretro gives both.
#[test]
fn priority_order_decides_who_fills() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "ES text", "ES Dev")?;
    let http = catalogue(&svc)?;
    let quest = id_of(&svc, "Quest")?;
    let progress = Go::default();
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    let report = svc.run_metadata(&trigger, true, &http, &progress)?;
    let details = svc.game_details(quest)?;
    assert_eq!(details.developer.as_deref(), Some("ES Dev"));
    assert_eq!(details.description.as_deref(), Some("ES text"));
    assert_eq!(details.genres.as_deref(), Some("RPG"));
    assert_eq!(of(&report, ScraperSource::Esde)?.filled, 3);
    assert_eq!(of(&report, ScraperSource::LibretroDb)?.matched, 2);
    let order: Vec<_> = progress.seen.lock().map_err(|_| "lock")?.clone();
    assert_eq!(order[0], ScraperSource::Esde, "{order:?}");
    assert!(order.contains(&ScraperSource::LibretroDb), "{order:?}");

    let other = tempfile::tempdir()?;
    let svc = library(other.path(), "ES text", "ES Dev")?;
    let http = catalogue(&svc)?;
    let mut config = svc.scraper_config()?;
    config
        .sources_order
        .retain(|s| *s != ScraperSource::LibretroDb);
    config.sources_order.insert(0, ScraperSource::LibretroDb);
    svc.set_scraper_config(&config)?;
    run_now(&svc, &http, true)?;
    let details = svc.game_details(id_of(&svc, "Quest")?)?;
    assert_eq!(details.developer.as_deref(), Some("Dev A"));
    assert_eq!(details.description.as_deref(), Some("ES text"));
    Ok(())
}

/// On a metered line the network sources are left out and nothing is requested; the offline
/// ES-DE source still runs. A switched-off source is not in the report at all.
#[test]
fn unmetered_rule_and_switches() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "ES text", "ES Dev")?;
    let http = catalogue(&svc)?;
    configure(
        &svc,
        ScrapeMode::MissingOnly,
        &[],
        &[ScraperSource::SteamStore],
    )?;
    let report = run_now(&svc, &http, false)?;
    assert!(http.requested_urls().is_empty());
    assert_eq!(of(&report, ScraperSource::Esde)?.status, SourceStatus::Done);
    for source in [ScraperSource::LibretroDb, ScraperSource::SteamGridDb] {
        assert_eq!(of(&report, source)?.status, SourceStatus::Metered);
    }
    assert!(of(&report, ScraperSource::SteamStore).is_err());
    assert_eq!(
        svc.game_details(id_of(&svc, "Quest")?)?
            .description
            .as_deref(),
        Some("ES text")
    );

    let mut config = svc.scraper_config()?;
    config.wifi_only = false;
    svc.set_scraper_config(&config)?;
    let report = run_now(&svc, &http, false)?;
    assert_eq!(
        of(&report, ScraperSource::LibretroDb)?.status,
        SourceStatus::Done
    );
    assert!(!http.requested_urls().is_empty());
    Ok(())
}

/// Force replaces what is there but not the user's own values, and a field the first source wrote
/// in the run is not overwritten by a lower one.
#[test]
fn force_all_keeps_protected_and_first_writer() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "Old text", "Old Dev")?;
    let http = catalogue(&svc)?;
    let (quest, blocks) = (id_of(&svc, "Quest")?, id_of(&svc, "Blocks")?);
    run_now(&svc, &http, true)?;
    assert_eq!(
        svc.game_details(quest)?.description.as_deref(),
        Some("Old text")
    );

    write_gamelist(dir.path(), "New text", "New Dev")?;
    svc.set_game_override(quest, MetaField::Developer, "Mine")?;
    configure(&svc, ScrapeMode::ForceAll, &[], &[])?;
    run_now(&svc, &http, true)?;
    let q = svc.game_details(quest)?;
    assert_eq!(q.description.as_deref(), Some("New text"));
    assert_eq!(q.developer.as_deref(), Some("Mine"));
    let b = svc.game_details(blocks)?;
    assert_eq!(
        b.developer.as_deref(),
        Some("ES Dev B"),
        "ES-DE wrote it first"
    );
    Ok(())
}

/// Chosen fields replace those fields and leave every other one alone.
#[test]
fn chosen_fields_touch_only_those() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "Old text", "Old Dev")?;
    let http = catalogue(&svc)?;
    let quest = id_of(&svc, "Quest")?;
    run_now(&svc, &http, true)?;

    write_gamelist(dir.path(), "New text", "New Dev")?;
    configure(&svc, ScrapeMode::ChosenFields, &[Field::Description], &[])?;
    run_now(&svc, &http, true)?;
    let q = svc.game_details(quest)?;
    assert_eq!(q.description.as_deref(), Some("New text"));
    assert_eq!(q.developer.as_deref(), Some("Old Dev"));
    Ok(())
}

/// A catalogue of art for the first game: a cover and a hero.
fn art_mock() -> MockHttpClient {
    let http = MockHttpClient::new();
    http.register(
        "/search/autocomplete/Quest",
        r#"{"success":true,"data":[{"id":7,"name":"Quest"}]}"#,
    );
    http.register(
        "/grids/game/7?dimensions=1024x1024",
        r#"{"success":true,"data":[{"url":"https://cdn2.steamgriddb.com/grid/q.png"}]}"#,
    );
    http.register(
        "/heroes/game/7",
        r#"{"success":true,"data":[{"url":"https://cdn2.steamgriddb.com/hero/q.png"}]}"#,
    );
    http.register("/logos/game/7", r#"{"success":true,"data":[]}"#);
    http.register(
        "/search/autocomplete/Blocks",
        r#"{"success":true,"data":[]}"#,
    );
    http.register("https://cdn2.steamgriddb.com/grid/q.png", "cover");
    http.register("https://cdn2.steamgriddb.com/hero/q.png", "hero");
    http
}

/// Art follows the modes: a refresh of the chosen kind asks again, the user's own file is never
/// replaced, and the other kinds stay as they are.
#[test]
fn art_modes_and_protected_files() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "x", "y")?;
    svc.set_steamgriddb_key(Some(KEY))?;
    let off = [
        ScraperSource::Esde,
        ScraperSource::SteamStore,
        ScraperSource::LibretroDb,
    ];
    configure(&svc, ScrapeMode::MissingOnly, &[], &off)?;
    let http = art_mock();
    let quest = id_of(&svc, "Quest")?;
    let report = run_now(&svc, &http, true)?;
    assert_eq!(of(&report, ScraperSource::SteamGridDb)?.filled, 2);

    let mine = dir.path().join("mine.png");
    std::fs::write(&mine, b"mine")?;
    svc.set_game_media(quest, MediaKind::Icon, Some(&mine.to_string_lossy()))?;
    configure(
        &svc,
        ScrapeMode::ChosenFields,
        &[Field::Cover, Field::Hero],
        &off,
    )?;
    let before = http.requested_urls().len();
    let report = run_now(&svc, &http, true)?;
    let asked = &http.requested_urls()[before..];
    assert!(asked.iter().any(|u| u.contains("/heroes/")), "{asked:?}");
    assert!(!asked.iter().any(|u| u.contains("/grids/")), "{asked:?}");
    assert!(!asked.iter().any(|u| u.contains("/logos/")), "{asked:?}");
    assert_eq!(of(&report, ScraperSource::SteamGridDb)?.filled, 1);
    let media = svc.game_media(quest)?;
    assert_eq!(media.icon.as_deref(), Some(&*mine.to_string_lossy()));
    Ok(())
}

/// The automatic triggers keep to their sources and to empty fields, whatever the mode.
#[test]
fn automatic_triggers_are_narrow() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "x", "y")?;
    let http = catalogue(&svc)?;
    configure(&svc, ScrapeMode::ForceAll, &[], &[])?;
    let hashed = svc.run_metadata(&MetaTrigger::AfterHashing, true, &http, &Go::default())?;
    assert_eq!(hashed.sources.len(), 1);
    assert_eq!(hashed.sources[0].source, ScraperSource::LibretroDb);
    assert_eq!(hashed.games, 2);
    let quest = id_of(&svc, "Quest")?;
    assert_eq!(svc.game_details(quest)?.developer.as_deref(), Some("Dev A"));

    // A later automatic run does not replace anything even though the mode says force.
    write_gamelist(dir.path(), "x", "y")?;
    svc.import_esde_gamelists()?;
    let again = svc.run_metadata(&MetaTrigger::AfterHashing, true, &http, &Go::default())?;
    assert_eq!(again.sources[0].filled, 0);
    assert_eq!(svc.game_details(quest)?.developer.as_deref(), Some("y"));

    // After a scan: art, the store details of Steam games and the HowLongToBeat times.
    let scanned = svc.run_metadata(&MetaTrigger::AfterScan(0), true, &http, &Go::default())?;
    let mut ran: Vec<ScraperSource> = scanned.sources.iter().map(|s| s.source).collect();
    ran.sort_by_key(|s| s.as_str());
    assert_eq!(
        ran,
        [
            ScraperSource::Hltb,
            ScraperSource::SteamGridDb,
            ScraperSource::SteamStore
        ]
    );
    let grid = scanned
        .sources
        .iter()
        .find(|s| s.source == ScraperSource::SteamGridDb)
        .ok_or("steamgriddb")?;
    assert_eq!(grid.status, SourceStatus::MissingKey);
    assert_eq!(svc.game_details(quest)?.developer.as_deref(), Some("y"));
    Ok(())
}

/// How long a test waits for something that should happen at once before it gives up.
const PATIENCE: Duration = Duration::from_secs(10);

/// A client whose first request waits until it is let go (or `PATIENCE` ran out), so the source
/// that uses it finishes after the ones that need no network.
struct Gated {
    /// The answers.
    inner: MockHttpClient,
    /// Says when the first request may go on.
    release: Mutex<Option<Receiver<()>>>,
}

impl Gated {
    /// A client that answers like `inner` once `release` fires.
    fn new(inner: MockHttpClient, release: Receiver<()>) -> Gated {
        Gated {
            inner,
            release: Mutex::new(Some(release)),
        }
    }

    /// Waits for the release the first time.
    fn wait(&self) {
        let rx = self.release.lock().ok().and_then(|mut r| r.take());
        if let Some(rx) = rx {
            let _ = rx.recv_timeout(PATIENCE);
        }
    }
}

impl HttpClient for Gated {
    fn get(&self, url: &str, h: &[(&str, &str)]) -> Result<HttpResponse, HttpError> {
        self.wait();
        self.inner.get(url, h)
    }
    fn get_bytes(&self, url: &str, h: &[(&str, &str)]) -> Result<Vec<u8>, HttpError> {
        self.wait();
        self.inner.get_bytes(url, h)
    }
    fn post_json(&self, url: &str, b: &str, h: &[(&str, &str)]) -> Result<HttpResponse, HttpError> {
        self.wait();
        self.inner.post_json(url, b, h)
    }
}

/// One progress event of a source.
type Event = (ScraperSource, u32, u32, SourceState);

/// Lets the gate go when ES-DE has ended, cancels the run from then on if `cancel` is set, and
/// records every event.
struct ReleaseOnEsde {
    /// The gate.
    release: Mutex<Sender<()>>,
    /// Whether the run is cancelled once ES-DE ended.
    cancel: bool,
    /// Set when ES-DE ended.
    esde_ended: AtomicBool,
    /// Every event, in the order it came.
    events: Mutex<Vec<Event>>,
    /// The sums sent.
    overall: Mutex<Vec<(u32, u32)>>,
}

impl ReleaseOnEsde {
    /// A listener that opens the gate behind `release`.
    fn new(release: Sender<()>, cancel: bool) -> ReleaseOnEsde {
        ReleaseOnEsde {
            release: Mutex::new(release),
            cancel,
            esde_ended: AtomicBool::new(false),
            events: Mutex::default(),
            overall: Mutex::default(),
        }
    }
}

impl ScrapeProgress for ReleaseOnEsde {
    fn on_game(&self, _: u32, _: u32) {}
    fn is_cancelled(&self) -> bool {
        self.cancel && self.esde_ended.load(Ordering::SeqCst)
    }
    fn on_source_progress(&self, source: ScraperSource, done: u32, total: u32, st: SourceState) {
        if let Ok(mut events) = self.events.lock() {
            events.push((source, done, total, st));
        }
        if source == ScraperSource::Esde && st == SourceState::Done {
            self.esde_ended.store(true, Ordering::SeqCst);
            if let Ok(tx) = self.release.lock() {
                let _ = tx.send(());
            }
        }
    }
    fn on_overall_progress(&self, done: u32, total: u32) {
        if let Ok(mut overall) = self.overall.lock() {
            overall.push((done, total));
        }
    }
}

/// libretro first in the order, ES-DE second, and a libretro that only answers once ES-DE
/// ended: the lower source writes first, the better one arrives later and still wins, in every
/// mode, with the same fields as a run one source after the other.
#[test]
fn a_better_source_that_arrives_late_still_wins() -> Res {
    for mode in [ScrapeMode::MissingOnly, ScrapeMode::ForceAll] {
        let dir = tempfile::tempdir()?;
        let svc = library(dir.path(), "ES text", "ES Dev")?;
        let mut config = svc.scraper_config()?;
        config.mode = mode;
        config
            .sources_order
            .retain(|s| *s != ScraperSource::LibretroDb);
        config.sources_order.insert(0, ScraperSource::LibretroDb);
        svc.set_scraper_config(&config)?;
        only(&svc, &[ScraperSource::Esde, ScraperSource::LibretroDb])?;
        let (tx, rx) = channel();
        let http = Gated::new(catalogue(&svc)?, rx);
        let progress = ReleaseOnEsde::new(tx, false);
        let trigger = MetaTrigger::Manual(ScrapeTarget::All);
        let start = Instant::now();
        let report = svc.run_metadata(&trigger, true, &http, &progress)?;
        assert!(start.elapsed() < PATIENCE, "the gate was opened by ES-DE");
        let quest = svc.game_details(id_of(&svc, "Quest")?)?;
        assert_eq!(quest.developer.as_deref(), Some("Dev A"), "{mode:?}");
        assert_eq!(quest.description.as_deref(), Some("ES text"), "{mode:?}");
        assert_eq!(quest.genres.as_deref(), Some("RPG"), "{mode:?}");
        let blocks = svc.game_details(id_of(&svc, "Blocks")?)?;
        assert_eq!(blocks.developer.as_deref(), Some("Dev B"), "{mode:?}");
        assert_eq!(of(&report, ScraperSource::LibretroDb)?.matched, 2);
    }
    Ok(())
}

/// Cancelling stops every thread: the source that waits on the network, and the one that waits
/// for it (thumbnails build on libretro), end as cancelled without being asked anything more.
#[test]
fn cancel_stops_every_source() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "ES text", "ES Dev")?;
    let keep = [
        ScraperSource::Esde,
        ScraperSource::LibretroDb,
        ScraperSource::Thumbnails,
    ];
    only(&svc, &keep)?;
    let (tx, rx) = channel();
    let http = Gated::new(catalogue(&svc)?, rx);
    let progress = ReleaseOnEsde::new(tx, true);
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    let start = Instant::now();
    let report = svc.run_metadata(&trigger, true, &http, &progress)?;
    assert!(start.elapsed() < PATIENCE);
    assert_eq!(
        of(&report, ScraperSource::Thumbnails)?.status,
        SourceStatus::Cancelled
    );
    assert_eq!(
        of(&report, ScraperSource::LibretroDb)?.status,
        SourceStatus::Cancelled
    );
    let urls = http.inner.requested_urls();
    assert!(
        urls.iter().all(|u| !u.contains("thumbnails.libretro.com")),
        "{urls:?}"
    );
    Ok(())
}

/// Every source that runs is announced and ends with its own final event, a source left out for
/// the connection says so, and the overall count goes from zero to the sum of the totals.
#[test]
fn progress_has_a_row_per_source_and_an_overall_sum() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "ES text", "ES Dev")?;
    configure(
        &svc,
        ScrapeMode::MissingOnly,
        &[],
        &[ScraperSource::SteamStore],
    )?;
    let (tx, rx) = channel();
    let http = Gated::new(catalogue(&svc)?, rx);
    let progress = ReleaseOnEsde::new(tx, false);
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    let report = svc.run_metadata(&trigger, false, &http, &progress)?;
    let events = progress.events.lock().map_err(|_| "lock")?.clone();
    let last = |source| events.iter().rev().find(|e| e.0 == source).copied();
    assert_eq!(
        last(ScraperSource::Esde).map(|e| e.3),
        Some(SourceState::Done)
    );
    let waiting = last(ScraperSource::LibretroDb).ok_or("libretro event")?;
    assert_eq!(waiting.3, SourceState::WaitingForWifi, "metered line");
    assert_eq!(report.games, 2);
    let overall = progress.overall.lock().map_err(|_| "lock")?.clone();
    assert_eq!(overall.first().map(|o| o.0), Some(0));
    let (done, total) = *overall.last().ok_or("overall")?;
    assert_eq!(done, total);
    assert!(total >= 2, "{overall:?}");
    Ok(())
}

/// A game the catalogue does not know is listed under the source, by its console, and a game
/// that was found is not; sources that remember nothing list nothing.
#[test]
fn unmatched_games_are_listed_by_source() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "ES text", "ES Dev")?;
    only(&svc, &[ScraperSource::LibretroDb])?;
    let http = catalogue(&svc)?;
    let quest = svc.game_hashes(id_of(&svc, "Quest")?)?[0].clone();
    let (sha1, crc) = (quest.sha1.ok_or("sha1")?, quest.crc32.ok_or("crc")?);
    let only_quest = format!(
        "clrmamepro (\n\tname \"Nintendo - Game Boy\"\n)\n\
         game (\n\tname \"Quest (USA)\"\n\trom ( name \"q.gb\" size 15 crc {crc} sha1 {sha1} )\n)\n"
    );
    http.register_exact(
        &dat_url("metadat/no-intro/Nintendo - Game Boy"),
        &only_quest,
    );
    run_now(&svc, &http, true)?;
    let lost = svc.unmatched_games(ScraperSource::LibretroDb)?;
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert_eq!(lost[0].game.id, id_of(&svc, "Blocks")?);
    assert_eq!(lost[0].game.platform_id, "gb");
    assert!(lost[0].game.platform_name.contains("Game Boy"), "{lost:?}");
    assert!(svc.unmatched_games(ScraperSource::Esde)?.is_empty());
    Ok(())
}

/// Switches off every source but `keep`.
fn only(svc: &Service, keep: &[ScraperSource]) -> Res {
    let mut config = svc.scraper_config()?;
    config.disabled_sources = config
        .sources_order
        .iter()
        .copied()
        .filter(|s| !keep.contains(s))
        .collect();
    svc.set_scraper_config(&config)?;
    Ok(())
}
