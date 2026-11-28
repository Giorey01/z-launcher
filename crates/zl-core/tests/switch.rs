//! The Switch source of the orchestrator (titledb, then Nintendo of Europe's store), over a mock
//! transport serving the shared fixtures of `fixtures/titledb/` and `fixtures/nintendo-eu/`: what
//! it fills, what it leaves alone, what it asks only once, and that a library with no Switch
//! game never downloads the catalogue.

use std::error::Error;
use std::path::Path;

use zl_core::{MetaReport, MetaTrigger, ScrapeProgress, ScrapeTarget, Service};
use zl_db::{MediaSource, MetaField, ScraperSource};
use zl_library::NoProgress;
use zl_net::MockHttpClient;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The catalogue files, as the mock serves them.
const IT_URL: &str = "https://raw.githubusercontent.com/blawar/titledb/master/IT.it.json";
/// The English catalogue file.
const US_URL: &str = "https://raw.githubusercontent.com/blawar/titledb/master/US.en.json";

/// Never cancels.
struct Go;

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// The text of a shared fixture.
fn fixture(folder: &str, name: &str) -> Result<String, Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    Ok(std::fs::read_to_string(path.join(folder).join(name))?)
}

/// A library with the Switch files `names` (in `roms/switch`) and a Game Boy game, with every
/// other source switched off and the texts asked in Italian.
fn library(dir: &Path, names: &[&str]) -> Result<Service, Box<dyn Error>> {
    let switch = dir.join("roms/switch");
    std::fs::create_dir_all(&switch)?;
    for name in names {
        std::fs::write(switch.join(name), b"switch-bytes")?;
    }
    let gb = dir.join("roms/gb");
    std::fs::create_dir_all(&gb)?;
    std::fs::write(gb.join("Quest.gb"), b"quest")?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    let mut config = svc.scraper_config()?;
    config.disabled_sources = vec![
        ScraperSource::Esde,
        ScraperSource::SteamStore,
        ScraperSource::LibretroDb,
        ScraperSource::SteamGridDb,
        ScraperSource::Hltb,
        ScraperSource::ScreenScraper,
        ScraperSource::GameTdb,
        ScraperSource::Thumbnails,
    ];
    config.wifi_only = false;
    svc.set_scraper_config(&config)?;
    svc.set_metadata_language("it");
    Ok(svc)
}

/// A server with the Italian and English catalogues, the art, and the store search.
fn server() -> Result<MockHttpClient, Box<dyn Error>> {
    let http = MockHttpClient::new();
    http.register(IT_URL, &fixture("titledb", "library-IT.it.json")?);
    http.register(US_URL, &fixture("titledb", "library-US.en.json")?);
    http.register("img-eshop.cdn.nintendo.net/i/icon-zelda", "zelda-cover");
    http.register("img-eshop.cdn.nintendo.net/i/banner-zelda", "zelda-hero");
    http.register("img-eshop.cdn.nintendo.net/i/shot-zelda-1", "shot-1");
    http.register("img-eshop.cdn.nintendo.net/i/shot-zelda-3", "shot-3");
    http.register("img-eshop.cdn.nintendo.net/i/icon-hk", "hk-cover");
    http.register(
        "searching.nintendo-europe.com",
        &fixture("nintendo-eu", "obscure.json")?,
    );
    http.register("nintendo.com/eu/media/images/obscure/1x1", "eu-cover");
    http.register("nintendo.com/eu/media/images/obscure/16x9", "eu-hero");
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

/// The files of a Switch library: Zelda (base and update), Hollow Knight (only in the English
/// catalogue) and a game neither catalogue has.
const FILES: [&str; 4] = [
    "Zelda Breath of the Wild [01007EF00011E000][v0].nsp",
    "Zelda Breath of the Wild [01007EF00011E800][v65536].nsp",
    "Hollow Knight [0100633007D48000][v0].nsp",
    "Obscure Indie.nsp",
];

/// Texts and art come from the catalogue of the app's language, a game missing there from the
/// English one, and the files are recorded under the eShop source.
#[test]
fn fills_texts_and_art_from_the_catalogues() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &FILES)?;
    let http = server()?;
    let report = run_now(&svc, &http)?;
    let one = report
        .sources
        .iter()
        .find(|s| s.source == ScraperSource::Switch);
    let one = one.ok_or("switch source")?;
    assert_eq!((one.matched, one.not_found), (3, 0), "{one:?}");

    let zelda = svc.game_details(id_of(&svc, "Zelda")?)?;
    assert_eq!(zelda.developer.as_deref(), Some("Nintendo EPD"));
    assert_eq!(zelda.release_date.as_deref(), Some("2017-03-03"));
    assert_eq!(zelda.genres.as_deref(), Some("Azione, Avventura"));
    assert_eq!(zelda.players, Some(1));
    assert!(zelda
        .description
        .as_deref()
        .is_some_and(|t| t.starts_with("Entra")));
    assert_eq!(std::fs::read(zelda.icon.ok_or("cover")?)?, b"zelda-cover");
    assert_eq!(std::fs::read(zelda.hero.ok_or("hero")?)?, b"zelda-hero");
    assert_eq!(
        zelda.screenshots.len(),
        2,
        "the screenshot off the eShop's host is refused"
    );

    let knight = svc.game_details(id_of(&svc, "Hollow")?)?;
    assert_eq!(
        knight.description.as_deref(),
        Some("Descend into a ruined kingdom.")
    );
    assert_eq!(std::fs::read(knight.icon.ok_or("cover")?)?, b"hk-cover");

    let obscure_id = id_of(&svc, "Obscure")?;
    let obscure = svc.game_details(obscure_id)?;
    assert_eq!(std::fs::read(obscure.icon.ok_or("cover")?)?, b"eu-cover");
    assert_eq!(std::fs::read(obscure.hero.ok_or("hero")?)?, b"eu-hero");
    let media = svc.game_media(obscure_id)?;
    assert!(
        media.screenshots.is_empty(),
        "the store search has no screenshots"
    );
    assert_eq!(report.sources.len(), 1);
    Ok(())
}

/// The cover is recorded under the eShop source, not under another store's.
#[test]
fn art_is_recorded_under_the_eshop_source() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &FILES)?;
    run_now(&svc, &server()?)?;
    let id = id_of(&svc, "Zelda")?;
    let items = svc.game_media(id)?.items;
    let sources: Vec<_> = items.iter().map(|m| m.source).collect();
    assert!(!sources.is_empty());
    assert!(
        sources.iter().all(|s| *s == MediaSource::Eshop),
        "{sources:?}"
    );
    Ok(())
}

/// A second run asks neither the catalogue nor the images nor the search again.
#[test]
fn answers_are_remembered() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &FILES)?;
    let http = server()?;
    run_now(&svc, &http)?;
    let before = http.requested_urls().len();
    assert!(before > 0);
    run_now(&svc, &http)?;
    assert_eq!(http.requested_urls().len(), before);
    Ok(())
}

/// A field the user edited is never written.
#[test]
fn keeps_user_edits() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &FILES)?;
    let zelda = id_of(&svc, "Zelda")?;
    svc.set_game_override(zelda, MetaField::Developer, "Mine")?;
    run_now(&svc, &server()?)?;
    assert_eq!(svc.game_details(zelda)?.developer.as_deref(), Some("Mine"));
    Ok(())
}

/// A library with no Switch game never downloads the catalogue or asks the store.
#[test]
fn no_switch_game_no_download() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &[])?;
    let http = server()?;
    let report = run_now(&svc, &http)?;
    assert!(
        http.requested_urls().is_empty(),
        "{:?}",
        http.requested_urls()
    );
    assert_eq!(report.sources.len(), 1);
    Ok(())
}

/// With no network and no copy of the catalogue the source reports being offline and records no
/// answer, so the games are asked again next time.
#[test]
fn offline_records_nothing() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path(), &FILES)?;
    let http = MockHttpClient::new();
    let report = run_now(&svc, &http)?;
    assert_eq!(report.sources[0].status, zl_core::SourceStatus::Offline);
    http.register(IT_URL, &fixture("titledb", "library-IT.it.json")?);
    http.register("img-eshop.cdn.nintendo.net", "art");
    let again = run_now(&svc, &http)?;
    assert_eq!(
        again.sources[0].matched, 1,
        "nothing was recorded as unknown"
    );
    Ok(())
}
