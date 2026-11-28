//! ScreenScraper as a source of the orchestrator, over a mock transport serving the shared
//! fixtures of `fixtures/screenscraper/`: what it fills, what it leaves alone, and how it stops
//! (no developer credentials, no account, refused account, quota).

use std::error::Error;
use std::path::Path;

use zl_core::{
    AccountCheck, MetaReport, MetaTrigger, ScrapeProgress, ScrapeTarget, Service, SourceStatus,
};
use zl_db::{MediaKind, MetaField, ScraperSource};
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
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/screenscraper");
    Ok(std::fs::read_to_string(path.join(name))?)
}

/// Two Game Boy games (Quest, Blocks), scanned and hashed, with every other source switched off
/// and ScreenScraper set up: developer credentials, an account, Italian texts.
fn library(dir: &Path) -> Result<Service, Box<dyn Error>> {
    let gb = dir.join("roms/gb");
    std::fs::create_dir_all(&gb)?;
    std::fs::write(gb.join("Quest.gb"), b"quest-rom-bytes")?;
    std::fs::write(gb.join("Blocks.gb"), b"blocks-rom-bytes")?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    svc.hash_pending(None)?;
    let mut config = svc.scraper_config()?;
    config.disabled_sources = vec![
        ScraperSource::Esde,
        ScraperSource::SteamStore,
        ScraperSource::LibretroDb,
        ScraperSource::SteamGridDb,
        ScraperSource::Hltb,
        ScraperSource::Switch,
        ScraperSource::GameTdb,
        ScraperSource::Thumbnails,
    ];
    svc.set_scraper_config(&config)?;
    assert!(svc.set_screenscraper_developer("dev", "devpw", "ZL"));
    svc.set_screenscraper_account(Some("retro"), Some("secret"))?;
    svc.set_metadata_language("it");
    Ok(svc)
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

/// A server that knows Quest (by its CRC32) and has its art, and not Blocks.
fn server(svc: &Service) -> Result<MockHttpClient, Box<dyn Error>> {
    let crc = |name| -> Result<String, Box<dyn Error>> {
        Ok(svc.game_hashes(id_of(svc, name)?)?[0]
            .crc32
            .clone()
            .ok_or("crc")?)
    };
    let http = MockHttpClient::new();
    http.register(&format!("crc={}", crc("Quest")?), &fixture("found.json")?);
    let blocks = format!("crc={}", crc("Blocks")?);
    http.register_status(&blocks, 404, &fixture("not_found.txt")?);
    http.register("box2d-wor", "cover-bytes");
    http.register("image.php?fanart", "hero-bytes");
    http.register("wheel-us", "logo-bytes");
    http.register("image.php?ss1", "shot-1");
    http.register("image.php?ss2", "shot-2");
    Ok(http)
}

/// The user's run on the whole library.
fn run_now(svc: &Service, http: &MockHttpClient) -> Result<MetaReport, Box<dyn Error>> {
    let trigger = MetaTrigger::Manual(ScrapeTarget::All);
    Ok(svc.run_metadata(&trigger, true, http, &Go)?)
}

/// The number of API requests seen so far.
fn api_requests(http: &MockHttpClient) -> usize {
    http.requested_urls()
        .iter()
        .filter(|u| u.contains("jeuInfos.php"))
        .count()
}

/// A found game fills its texts in the app's language and its art; a game ScreenScraper does not
/// know is remembered, and nothing is asked twice.
#[test]
fn fills_texts_and_art_and_remembers_answers() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = server(&svc)?;
    let report = run_now(&svc, &http)?;
    let one = &report.sources[0];
    assert_eq!(one.source, ScraperSource::ScreenScraper);
    assert_eq!(one.status, SourceStatus::Done);
    assert_eq!((one.matched, one.not_found), (1, 1));

    let quest = id_of(&svc, "Quest")?;
    let d = svc.game_details(quest)?;
    assert!(d
        .description
        .as_deref()
        .is_some_and(|t| t.starts_with("Un idraulico")));
    assert_eq!(d.developer.as_deref(), Some("Nintendo"));
    assert_eq!(
        d.genres.as_deref(),
        Some("Piattaforme, Piattaforme / Corsa")
    );
    assert_eq!((d.players, d.rating), (Some(2), Some(4.5)));
    assert_eq!(d.release_date.as_deref(), Some("1985-09-13"));
    let cover = d.icon.ok_or("cover")?;
    assert_eq!(std::fs::read(&cover)?, b"cover-bytes");
    assert!(d.hero.is_some() && d.logo.is_some());
    assert_eq!(d.screenshots.len(), 2);
    let kinds: Vec<_> = svc
        .game_media(quest)?
        .items
        .iter()
        .filter(|m| m.kind == MediaKind::Icon)
        .map(|m| m.source)
        .collect();
    assert_eq!(kinds, [zl_db::MediaSource::ScreenScraper]);

    let asked = api_requests(&http);
    assert_eq!(asked, 2);
    run_now(&svc, &http)?;
    assert_eq!(api_requests(&http), asked, "answers are remembered");
    Ok(())
}

/// A field the user edited is never written, and the digests, size, name and system go with the
/// request.
#[test]
fn keeps_user_edits_and_asks_with_the_digests() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = server(&svc)?;
    let quest = id_of(&svc, "Quest")?;
    svc.set_game_override(quest, MetaField::Developer, "Mine")?;
    run_now(&svc, &http)?;
    assert_eq!(svc.game_details(quest)?.developer.as_deref(), Some("Mine"));
    let urls = http.requested_urls();
    let url = urls
        .iter()
        .find(|u| u.contains("jeuInfos") && u.contains("Quest.gb"))
        .ok_or("url")?;
    for part in [
        "systemeid=9",
        "romtaille=15",
        "romnom=Quest.gb",
        "sha1=",
        "md5=",
    ] {
        assert!(url.contains(part), "{part} missing from {url}");
    }
    Ok(())
}

/// Without the build's developer credentials the source is unavailable and nothing is asked.
#[test]
fn without_developer_credentials_it_is_unavailable() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    assert!(!svc.set_screenscraper_developer("", "", ""));
    assert!(!svc.screenscraper_state().available);
    let http = server(&svc)?;
    let report = run_now(&svc, &http)?;
    assert_eq!(report.sources[0].status, SourceStatus::Unavailable);
    assert!(http.requested_urls().is_empty());
    Ok(())
}

/// Without the user's account the source reports a missing key and asks nothing.
#[test]
fn without_an_account_it_asks_for_one() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    svc.set_screenscraper_account(None, None)?;
    let http = server(&svc)?;
    let report = run_now(&svc, &http)?;
    assert_eq!(report.sources[0].status, SourceStatus::MissingKey);
    assert!(http.requested_urls().is_empty());
    Ok(())
}

/// A refused account stops the run at the first game.
#[test]
fn a_refused_account_stops_the_run() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = MockHttpClient::new();
    http.register_status("jeuInfos.php", 401, &fixture("bad_credentials.txt")?);
    let report = run_now(&svc, &http)?;
    assert_eq!(report.sources[0].status, SourceStatus::KeyRefused);
    assert_eq!(api_requests(&http), 1);
    Ok(())
}

/// A used-up quota stops the run, and the next run the same day does not ask at all.
#[test]
fn quota_stops_the_run_and_is_remembered() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = MockHttpClient::new();
    http.register_status("jeuInfos.php", 430, &fixture("quota_exceeded.txt")?);
    let report = run_now(&svc, &http)?;
    assert_eq!(report.sources[0].status, SourceStatus::QuotaReached);
    assert_eq!(api_requests(&http), 1);
    let again = run_now(&svc, &http)?;
    assert_eq!(again.sources[0].status, SourceStatus::QuotaReached);
    assert_eq!(api_requests(&http), 1, "no request after the quota");
    Ok(())
}

/// An answer that says the day's requests are all used also stops the run after that game.
#[test]
fn a_quota_in_the_answer_stops_after_the_game() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = MockHttpClient::new();
    http.register("jeuInfos.php", &fixture("multilang.json")?);
    let report = run_now(&svc, &http)?;
    assert_eq!(report.sources[0].status, SourceStatus::QuotaReached);
    assert_eq!(api_requests(&http), 1);
    assert_eq!(report.sources[0].matched, 1);
    Ok(())
}

/// The account: stored in the secret store, replaced, kept when only the name changes, removed;
/// the check goes through the server and a missing developer is "unavailable".
#[test]
fn account_storage_and_check() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    assert_eq!(svc.screenscraper_state().user.as_deref(), Some("retro"));
    svc.set_screenscraper_account(Some("other"), None)?;
    assert_eq!(svc.screenscraper_state().user.as_deref(), Some("other"));
    assert!(svc
        .set_screenscraper_account(Some("  "), Some("x"))
        .is_err());
    assert!(svc.set_screenscraper_account(None, Some("x")).is_err());
    let long = "x".repeat(500);
    assert!(svc
        .set_screenscraper_account(Some(&long), Some("x"))
        .is_err());

    let http = MockHttpClient::new();
    http.register("ssuserInfos.php", &fixture("no_game.json")?);
    assert_eq!(
        svc.check_screenscraper_account("other", None, &http),
        AccountCheck::Valid
    );
    let refused = MockHttpClient::new();
    refused.register_status("ssuserInfos.php", 401, &fixture("bad_credentials.txt")?);
    assert_eq!(
        svc.check_screenscraper_account("other", Some("bad"), &refused),
        AccountCheck::Refused
    );
    let empty = MockHttpClient::new();
    assert_eq!(
        svc.check_screenscraper_account("other", Some("pw"), &empty),
        AccountCheck::Offline
    );
    svc.set_screenscraper_account(None, None)?;
    assert_eq!(svc.screenscraper_state().user, None);
    svc.set_screenscraper_developer("", "", "");
    assert_eq!(
        svc.check_screenscraper_account("a", Some("b"), &http),
        AccountCheck::Unavailable
    );
    Ok(())
}
