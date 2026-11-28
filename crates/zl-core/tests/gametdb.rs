//! The GameTDB source of the orchestrator, over a mock transport serving zips of the shared
//! fixtures of `fixtures/gametdb/`: the id is read from the disc files, a name is the fallback,
//! the texts come in Italian first, answers are remembered, and a platform GameTDB does not cover
//! never downloads a dump.

use std::error::Error;
use std::io::{Cursor, Write};
use std::path::Path;

use zl_core::{MetaReport, MetaTrigger, ScrapeProgress, ScrapeTarget, Service, SourceStatus};
use zl_db::{MetaField, ScraperSource};
use zl_library::NoProgress;
use zl_net::MockHttpClient;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Never cancels.
struct Go;

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// The text of a shared fixture.
fn fixture(name: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gametdb");
    Ok(std::fs::read_to_string(path.join(name))?)
}

/// The first 0x20 bytes of a disc: the id, then the magic word of a Wii or a GameCube disc.
fn disc(id: &str, wii: bool) -> Vec<u8> {
    let mut head = vec![0u8; 0x20];
    head[..6].copy_from_slice(id.as_bytes());
    let (at, magic) = if wii {
        (0x18, [0x5D, 0x1C, 0x9E, 0xA3])
    } else {
        (0x1C, [0xC2, 0x33, 0x9F, 0x3D])
    };
    head[at..at + 4].copy_from_slice(&magic);
    head
}

/// The files of the library: two Wii discs (one with an id, one named like a game of the dump),
/// a GameCube disc, a Wii file that is no disc, and a Super Nintendo game.
fn write_files(dir: &Path) -> Res {
    for folder in ["wii", "gc", "snes"] {
        std::fs::create_dir_all(dir.join("roms").join(folder))?;
    }
    let roms = dir.join("roms");
    std::fs::write(roms.join("wii/Mario Galaxy.iso"), disc("RMGE01", true))?;
    std::fs::write(
        roms.join("wii/Super Smash Bros. Melee.iso"),
        b"not a disc at all",
    )?;
    std::fs::write(roms.join("wii/Racing.iso"), b"not a disc either")?;
    std::fs::write(roms.join("gc/Melee.iso"), disc("GALE01", false))?;
    std::fs::write(roms.join("snes/Quest.sfc"), b"quest")?;
    Ok(())
}

/// A library of those files, every other source switched off, the texts asked in `language`.
fn library(dir: &Path, language: &str) -> Result<Service, Box<dyn Error>> {
    write_files(dir)?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let mut config = svc.scraper_config()?;
    config.disabled_sources = svc
        .scraper_config()?
        .sources_order
        .into_iter()
        .filter(|s| *s != ScraperSource::GameTdb)
        .collect();
    config.wifi_only = false;
    svc.set_scraper_config(&config)?;
    svc.set_metadata_language(language);
    Ok(svc)
}

/// The zip of a dump as the site serves it.
fn zip_of(stem: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut out = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file(format!("{stem}.xml"), options)?;
    zip.write_all(fixture(&format!("{stem}.xml"))?.as_bytes())?;
    zip.finish()?;
    Ok(out.into_inner())
}

/// A server with the Wii dump.
fn server() -> Result<MockHttpClient, Box<dyn Error>> {
    let http = MockHttpClient::new();
    http.register_bytes("gametdb.com/wiitdb.zip", &zip_of("wiitdb")?);
    Ok(http)
}

/// The user's run on the whole library.
fn run_now(svc: &Service, http: &MockHttpClient) -> Result<MetaReport, Box<dyn Error>> {
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    Ok(svc.run_metadata(&trigger, true, http, &Go)?)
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

/// A disc is found by the id in its header, a file that is no disc by its name, and the texts
/// come in Italian when the dump has them; a name two games share fills nothing.
#[test]
fn fills_by_id_then_by_name_in_italian() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "en")?;
    let report = run_now(&svc, &server()?)?;
    let one = report
        .sources
        .iter()
        .find(|s| s.source == ScraperSource::GameTdb);
    let one = one.ok_or("gametdb source")?;
    assert_eq!(one.status, SourceStatus::Done);
    assert_eq!((one.matched, one.not_found), (3, 1), "{one:?}");

    let galaxy = svc.game_details(id_of(&svc, "Mario Galaxy")?)?;
    assert_eq!(galaxy.developer.as_deref(), Some("Nintendo EAD Tokyo"));
    assert_eq!(galaxy.release_date.as_deref(), Some("2007-11-12"));
    assert_eq!(galaxy.genres.as_deref(), Some("Platform, Action"));
    assert_eq!(galaxy.players, Some(2));
    let text = galaxy.description.as_deref().unwrap_or_default();
    assert!(text.starts_with("Mario viaggia"), "Italian first: {text}");

    let melee = svc.game_details(id_of(&svc, "Melee")?)?;
    assert_eq!(melee.publisher.as_deref(), Some("Nintendo"));
    let named = svc.game_details(id_of(&svc, "Super Smash")?)?;
    assert_eq!(
        named.developer.as_deref(),
        Some("HAL Laboratory"),
        "by its name"
    );
    let racing = svc.game_details(id_of(&svc, "Racing")?)?;
    assert!(racing.description.is_none() && racing.publisher.is_none());
    Ok(())
}

/// The dump is downloaded once, and a second run asks nothing and reads nothing again.
#[test]
fn the_dump_and_the_answers_are_remembered() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "it")?;
    let http = server()?;
    run_now(&svc, &http)?;
    assert_eq!(
        http.requested_urls().len(),
        1,
        "{:?}",
        http.requested_urls()
    );
    run_now(&svc, &http)?;
    assert_eq!(http.requested_urls().len(), 1);
    Ok(())
}

/// A field the user edited is never written.
#[test]
fn keeps_user_edits() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "it")?;
    let galaxy = id_of(&svc, "Mario Galaxy")?;
    svc.set_game_override(galaxy, MetaField::Developer, "Mine")?;
    run_now(&svc, &server()?)?;
    assert_eq!(svc.game_details(galaxy)?.developer.as_deref(), Some("Mine"));
    Ok(())
}

/// A library with no platform GameTDB covers never downloads a dump.
#[test]
fn no_covered_platform_no_download() -> Res {
    let dir = tempfile::tempdir()?;
    std::fs::create_dir_all(dir.path().join("roms/snes"))?;
    std::fs::write(dir.path().join("roms/snes/Quest.sfc"), b"quest")?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&dir.path().join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let mut config = svc.scraper_config()?;
    config.wifi_only = false;
    config.disabled_sources = config
        .sources_order
        .iter()
        .copied()
        .filter(|s| *s != ScraperSource::GameTdb)
        .collect();
    svc.set_scraper_config(&config)?;
    let http = server()?;
    run_now(&svc, &http)?;
    assert!(http.requested_urls().is_empty());
    Ok(())
}

/// With no network and no copy of the dump the source is offline and records no answer, so the
/// next run asks again.
#[test]
fn offline_records_nothing() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), "it")?;
    let report = run_now(&svc, &MockHttpClient::new())?;
    let one = report
        .sources
        .iter()
        .find(|s| s.source == ScraperSource::GameTdb);
    assert_eq!(one.ok_or("source")?.matched, 0);
    let again = run_now(&svc, &server()?)?;
    let one = again
        .sources
        .iter()
        .find(|s| s.source == ScraperSource::GameTdb);
    assert_eq!(one.ok_or("source")?.matched, 3);
    Ok(())
}
