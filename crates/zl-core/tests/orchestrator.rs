//! The metadata orchestrator over ES-DE gamelists, libretro-database and SteamGridDB served by a
//! mock transport: priority order, the three modes, protected fields, the unmetered rule and the
//! automatic triggers.

use std::error::Error;
use std::path::Path;

use zl_core::{
    MetaReport, MetaTrigger, ScrapeProgress, ScrapeTarget, Service, SourceReport, SourceStatus,
};
use zl_db::{MediaKind, MetaField, ScrapeMode, ScraperSource};
use zl_library::NoProgress;
use zl_meta::sources::libretro::cache::dat_url;
use zl_meta::Field;
use zl_net::MockHttpClient;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// A key of a plausible shape.
const KEY: &str = "0123456789abcdef0123456789abcdef";

/// Never cancels, and remembers which sources it was told about.
#[derive(Default)]
struct Go {
    /// The sources announced, in order.
    seen: std::sync::Mutex<Vec<ScraperSource>>,
}

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
    fn on_source(&self, source: ScraperSource) {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(source);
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

/// The automatic triggers keep to their source and to empty fields, whatever the mode.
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

    let scanned = svc.run_metadata(&MetaTrigger::AfterScan(0), true, &http, &Go::default())?;
    assert_eq!(scanned.sources.len(), 1);
    assert_eq!(scanned.sources[0].source, ScraperSource::SteamGridDb);
    assert_eq!(scanned.sources[0].status, SourceStatus::MissingKey);
    Ok(())
}
