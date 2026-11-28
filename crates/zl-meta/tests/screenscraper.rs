//! ScreenScraper: the shared cases of `fixtures/screenscraper/` through the pure parser, and the
//! client over a mock transport (the request it builds, the errors it maps, the hosts it trusts).

use std::path::{Path, PathBuf};

use serde_json::Value;
use zl_meta::{
    parse_answer, screenscraper_system, MetaError, ScreenScraper, ScreenScraperAccount,
    ScreenScraperDeveloper, ScreenScraperFailure, ScreenScraperQuery,
};
use zl_net::MockHttpClient;

/// Result type of the tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The fixture folder.
fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/screenscraper")
}

/// The text of a fixture file.
fn read(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::read_to_string(dir().join(name))?)
}

/// Every case of `cases.json` gives the outcome it names: a game, nothing, or one failure.
#[test]
fn shared_cases() -> TestResult {
    let cases: Value = serde_json::from_str(&read("cases.json")?)?;
    for case in cases.as_array().ok_or("cases")? {
        let status = u16::try_from(case["status"].as_u64().ok_or("status")?)?;
        let body = read(case["file"].as_str().ok_or("file")?)?;
        let language = case["language"].as_str().ok_or("language")?;
        let got = parse_answer(status, &body, language, "en");
        let expected = case["outcome"].as_str().ok_or("outcome")?;
        let seen = match &got {
            Ok(answer) if answer.game.is_some() => "game".to_string(),
            Ok(_) => "none".to_string(),
            Err(failure) => format!("{failure:?}"),
        };
        assert_eq!(seen, expected, "{case}");
    }
    Ok(())
}

/// A full answer: texts in the app's language, the world title, the best region's art.
#[test]
fn reads_a_found_game_in_italian() -> TestResult {
    let answer = parse_answer(200, &read("found.json")?, "it", "en")?;
    let game = answer.game.ok_or("game")?;
    assert_eq!(game.title.as_deref(), Some("Super Mario Bros."));
    assert_eq!(
        game.description.as_deref(),
        Some("Un idraulico attraversa il Regno dei Funghi per salvare la principessa.")
    );
    assert_eq!(game.release_date.as_deref(), Some("1985-09-13"));
    assert_eq!(game.developer.as_deref(), Some("Nintendo"));
    assert_eq!(game.publisher.as_deref(), Some("Nintendo"));
    assert_eq!(
        game.genres.as_deref(),
        Some("Piattaforme, Piattaforme / Corsa")
    );
    assert_eq!(game.players, Some(2));
    assert_eq!(game.rating, Some(4.5));
    assert_eq!(
        game.cover.as_deref(),
        Some("https://screenscraper.fr/image.php?box2d-wor")
    );
    assert_eq!(game.screenshots.len(), 2);
    assert_eq!(
        game.logo.as_deref(),
        Some("https://screenscraper.fr/image.php?wheel-us")
    );
    assert_eq!(
        game.hero.as_deref(),
        Some("https://screenscraper.fr/image.php?fanart")
    );
    let quota = answer.quota.ok_or("quota")?;
    assert_eq!((quota.max_threads, quota.requests_today), (1, 41));
    assert!(!quota.reached());
    Ok(())
}

/// The same answer in English reads the English texts; a language the answer lacks falls back to
/// English, then to whatever text exists.
#[test]
fn language_falls_back_to_english_then_anything() -> TestResult {
    let english = parse_answer(200, &read("found.json")?, "en", "en")?;
    let text = english.game.and_then(|g| g.description);
    assert_eq!(
        text.as_deref(),
        Some("A plumber crosses the Mushroom Kingdom to save the princess.")
    );
    let spanish = parse_answer(200, &read("found.json")?, "es", "en")?;
    assert_eq!(
        spanish.game.and_then(|g| g.genres).as_deref(),
        Some("Platform, Platform / Run")
    );
    let only_others = parse_answer(200, &read("multilang.json")?, "it", "en")?;
    let game = only_others.game.ok_or("game")?;
    assert_eq!(game.description.as_deref(), Some("Ein Testspiel."));
    assert_eq!(game.genres.as_deref(), Some("Aventure"));
    assert_eq!(game.title.as_deref(), Some("Sample Quest"));
    assert_eq!(game.release_date.as_deref(), Some("1999"));
    assert_eq!(game.players, Some(4));
    assert_eq!(game.rating, None, "a zero rating means not rated");
    assert!(game.cover.is_none() && game.screenshots.is_empty());
    assert!(only_others.quota.ok_or("quota")?.reached());
    Ok(())
}

/// A body that is neither JSON nor a known failure is unreadable, not a game.
#[test]
fn unknown_text_is_unreadable() {
    assert_eq!(
        parse_answer(200, "<html>oops</html>", "en", "en").map(|a| a.game),
        Err(ScreenScraperFailure::Unreadable)
    );
}

/// The developer credentials of a build: any blank part means there are none.
#[test]
fn developer_needs_all_three_parts() {
    assert!(ScreenScraperDeveloper::new("id", "pw", "App").is_some());
    assert!(ScreenScraperDeveloper::new("id", " ", "App").is_none());
    assert!(ScreenScraperDeveloper::new("", "pw", "App").is_none());
    assert!(ScreenScraperDeveloper::new("id", "pw", "").is_none());
}

/// The client under test, over `http`.
fn client(http: &MockHttpClient) -> Result<ScreenScraper<'_>, Box<dyn std::error::Error>> {
    let dev = ScreenScraperDeveloper::new("dev id", "dev&pw", "Z Launcher").ok_or("dev")?;
    let account = ScreenScraperAccount {
        user: "retro fan".into(),
        password: "p@ss".into(),
    };
    Ok(ScreenScraper::new(http, &dev, &account, "it"))
}

/// The request carries both credentials, the digests, the size, the file name and the system,
/// all escaped, and the answer comes back read.
#[test]
fn lookup_builds_the_request() -> TestResult {
    let http = MockHttpClient::new();
    http.register("jeuInfos.php", &read("found.json")?);
    let query = ScreenScraperQuery {
        system_id: screenscraper_system("nes"),
        crc32: Some("AABBCCDD"),
        md5: Some("0123"),
        sha1: Some("4567"),
        size: Some(40976),
        file_name: "Super Mario Bros (World).nes",
    };
    let answer = client(&http)?.lookup(&query)?;
    assert!(answer.game.is_some());
    let urls = http.requested_urls();
    let url = urls.first().ok_or("no request")?;
    for part in [
        "https://api.screenscraper.fr/api2/jeuInfos.php?",
        "devid=dev%20id",
        "devpassword=dev%26pw",
        "softname=Z%20Launcher",
        "output=json",
        "ssid=retro%20fan",
        "sspassword=p%40ss",
        "systemeid=3",
        "crc=AABBCCDD",
        "md5=0123",
        "sha1=4567",
        "romtaille=40976",
        "romnom=Super%20Mario%20Bros%20%28World%29.nes",
    ] {
        assert!(url.contains(part), "{part} missing from {url}");
    }
    Ok(())
}

/// A request with nothing but a file name still carries the file name and no empty digests.
#[test]
fn lookup_by_name_only_leaves_out_the_rest() -> TestResult {
    let http = MockHttpClient::new();
    http.register_status("jeuInfos.php", 404, &read("not_found.txt")?);
    let query = ScreenScraperQuery {
        file_name: "Game.sfc",
        ..ScreenScraperQuery::default()
    };
    assert!(client(&http)?.lookup(&query)?.game.is_none());
    let url = http.requested_urls().remove(0);
    assert!(url.contains("romnom=Game.sfc"));
    for absent in ["crc=", "md5=", "sha1=", "systemeid=", "romtaille="] {
        assert!(!url.contains(absent), "{absent} in {url}");
    }
    Ok(())
}

/// A refused account, a refused developer and a used-up quota are three different errors.
#[test]
fn failures_map_to_their_errors() -> TestResult {
    let query = ScreenScraperQuery::default();
    let cases = [
        (401, "bad_credentials.txt"),
        (401, "bad_developer.txt"),
        (430, "quota_exceeded.txt"),
    ];
    let mut seen = Vec::new();
    for (status, file) in cases {
        let http = MockHttpClient::new();
        http.register_status("jeuInfos.php", status, &read(file)?);
        seen.push(match client(&http)?.lookup(&query) {
            Err(MetaError::AuthRequired { .. }) => "auth",
            Err(MetaError::Unavailable { .. }) => "unavailable",
            Err(MetaError::QuotaExceeded { .. }) => "quota",
            _ => "other",
        });
    }
    assert_eq!(seen, ["auth", "unavailable", "quota"]);
    let http = MockHttpClient::new();
    http.register_status("jeuInfos.php", 500, "boom");
    assert!(matches!(
        client(&http)?.lookup(&query),
        Err(MetaError::Network(_))
    ));
    Ok(())
}

/// The account check reads the limits from `ssuserInfos.php`.
#[test]
fn account_check_reads_the_limits() -> TestResult {
    let http = MockHttpClient::new();
    http.register("ssuserInfos.php", &read("no_game.json")?);
    let quota = client(&http)?.check_account()?;
    assert_eq!(quota.max_requests_per_day, 20000);
    Ok(())
}

/// Only HTTPS addresses on ScreenScraper's hosts are downloaded, and the credentials are added
/// when the address lacks them.
#[test]
fn download_trusts_only_its_own_hosts() -> TestResult {
    let http = MockHttpClient::new();
    http.register("mediaJeu.php", "bytes");
    let ss = client(&http)?;
    for bad in [
        "http://screenscraper.fr/mediaJeu.php",
        "https://evil.example/screenscraper.fr/mediaJeu.php",
        "https://screenscraper.fr.evil.example/mediaJeu.php",
    ] {
        assert!(
            matches!(ss.download(bad), Err(MetaError::Parse(_))),
            "{bad}"
        );
    }
    assert!(http.requested_urls().is_empty());
    assert_eq!(
        ss.download("https://api.screenscraper.fr/api2/mediaJeu.php?media=ss")?,
        b"bytes"
    );
    let url = http.requested_urls().remove(0);
    assert!(url.contains("media=ss&devid=dev%20id"), "{url}");
    Ok(())
}

/// Every platform of the system table exists in the launcher's list, and the ones the task names
/// are covered.
#[test]
fn system_table_matches_the_platform_list() -> TestResult {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/platforms.json");
    let data: Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let ids: Vec<&str> = data["platforms"]
        .as_array()
        .ok_or("platforms")?
        .iter()
        .filter_map(|p| p["id"].as_str())
        .collect();
    for platform in zl_meta::sources::screenscraper::systems::platforms() {
        assert!(ids.contains(&platform), "{platform} is not a platform");
    }
    for needed in [
        "switch", "wiiu", "n3ds", "psvita", "ps2", "ps3", "gc", "wii", "mame",
    ] {
        assert!(screenscraper_system(needed).is_some(), "{needed}");
    }
    assert_eq!(screenscraper_system("windows"), None);
    Ok(())
}
