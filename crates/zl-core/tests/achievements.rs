//! Achievements end to end over a scanned library and the mock transport: the account, the hash
//! of a ROM and its match, the cache, matching by hand, the check after a session, and Steam.

use std::error::Error;
use std::path::{Path, PathBuf};

use zl_core::{AchievementsProblem, CoreError, Service};
use zl_library::NoProgress;
use zl_net::MockHttpClient;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// The RetroAchievements hash of the Game Boy ROM below (`fixtures/achievements/hashes.json`,
/// case "gb whole file": 32 KiB, seed 1).
const GB_HASH: &str = "381341600ecb892c9034e36402ce051d";

/// The text of a fixture file.
fn fixture(path: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/achievements");
    std::fs::read_to_string(dir.join(path)).unwrap_or_default()
}

/// The ROM of a case of the fixture: byte i is `(i*131 + (i>>8)*17 + seed) & 255`.
fn rom(size: usize, seed: usize) -> Vec<u8> {
    (0..size)
        .map(|i| ((i * 131 + (i >> 8) * 17 + seed) & 0xFF) as u8)
        .collect()
}

/// A service over a library of a Game Boy ROM, a Switch file and a Steam game.
fn library() -> Result<(tempfile::TempDir, Service, PathBuf), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let roms = dir.path().join("roms");
    std::fs::create_dir_all(roms.join("gb"))?;
    std::fs::create_dir_all(roms.join("switch"))?;
    std::fs::create_dir_all(roms.join("steam"))?;
    std::fs::write(roms.join("gb/Quest.gb"), rom(32768, 1))?;
    std::fs::write(roms.join("switch/Other.nsp"), b"nsp")?;
    std::fs::write(roms.join("steam/Hades.steamappid"), "[steamappid] 440\n")?;
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&roms.to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    Ok((dir, svc, roms))
}

/// The id of the game with this title.
fn id_of(svc: &Service, title: &str) -> Result<i64, Box<dyn Error>> {
    svc.games(None)?
        .into_iter()
        .find(|g| g.title == title)
        .map(|g| g.id)
        .ok_or_else(|| format!("no game {title}").into())
}

/// How many requests went to a URL containing `part`.
fn calls(http: &MockHttpClient, part: &str) -> usize {
    http.requested_urls()
        .iter()
        .filter(|u| u.contains(part))
        .count()
}

/// A mock that knows the Game Boy ROM and answers the progress with `file`.
fn site(progress: &str) -> MockHttpClient {
    let http = MockHttpClient::new();
    http.register(&format!("m={GB_HASH}"), &fixture("ra/gameid_found.json"));
    http.register("API_GetGameInfoAndUserProgress", &fixture(progress));
    http
}

#[test]
fn the_account_is_checked_and_kept() -> Res {
    let (_dir, svc, _) = library()?;
    assert_eq!(
        svc.check_ra_account(&MockHttpClient::new())?,
        Some(AchievementsProblem::NoAccount)
    );
    assert_eq!(
        svc.set_ra_account(Some("two words"), None),
        Err(CoreError::InvalidInput)
    );
    svc.set_ra_account(Some("Tester"), Some("abc123"))?;
    let account = svc.ra_account()?;
    assert!(account.has_key);
    assert_eq!(account.user.as_deref(), Some("Tester"));
    let http = MockHttpClient::new();
    http.register("API_GetUserProfile", &fixture("ra/profile.json"));
    assert_eq!(svc.check_ra_account(&http)?, None);
    http.register_status("API_GetUserProfile", 401, "{}");
    assert_eq!(
        svc.check_ra_account(&http)?,
        Some(AchievementsProblem::KeyRefused)
    );
    svc.set_ra_account(None, Some(""))?;
    assert!(!svc.ra_account()?.has_key, "a blank key removes it");
    Ok(())
}

#[test]
fn a_rom_is_hashed_matched_and_read_once_per_ttl() -> Res {
    let (_dir, svc, _) = library()?;
    let id = id_of(&svc, "Quest")?;
    let http = site("ra/game_progress.json");
    let none = svc.achievements(id, &http, "english", false)?;
    assert_eq!(none.problem, Some(AchievementsProblem::NoAccount));
    assert_eq!(calls(&http, "dorequest"), 0, "no account, no request");
    svc.set_ra_account(Some("Tester"), Some("abc123"))?;
    assert_eq!(svc.achievements_badge(id)?, None);
    let view = svc.achievements(id, &http, "english", false)?;
    assert_eq!(view.problem, None);
    assert_eq!(view.matched_by.as_deref(), Some("hash"));
    let set = view.set.ok_or("no set")?;
    assert_eq!((set.total(), set.unlocked(), set.hardcore()), (3, 2, 1));
    assert_eq!(svc.achievements_badge(id)?.as_deref(), Some("2/3"));
    svc.achievements(id, &http, "english", false)?;
    assert_eq!(calls(&http, "API_GetGameInfo"), 1, "the cache answers");
    assert_eq!(calls(&http, "dorequest"), 1, "the hash is asked once");
    svc.achievements(id, &http, "english", true)?;
    assert_eq!(calls(&http, "API_GetGameInfo"), 2, "force asks again");
    assert_eq!(calls(&http, "dorequest"), 1, "the match is kept");
    Ok(())
}

#[test]
fn unsupported_platforms_and_unknown_hashes_say_so_and_can_be_matched_by_hand() -> Res {
    let (_dir, svc, roms) = library()?;
    svc.set_ra_account(Some("Tester"), Some("abc123"))?;
    let http = site("ra/game_progress.json");
    let other = id_of(&svc, "Other")?;
    assert_eq!(
        svc.achievements(other, &http, "english", false)?.problem,
        Some(AchievementsProblem::Unsupported)
    );
    // A changed ROM the site does not know.
    std::fs::write(roms.join("gb/Quest.gb"), rom(32768, 9))?;
    svc.scan(&NoProgress)?;
    let id = id_of(&svc, "Quest")?;
    let unknown = MockHttpClient::new();
    unknown.register("dorequest", &fixture("ra/gameid_unknown.json"));
    unknown.register("API_GetGameList", &fixture("ra/game_list.json"));
    unknown.register(
        "API_GetGameInfoAndUserProgress",
        &fixture("ra/game_progress.json"),
    );
    assert_eq!(
        svc.achievements(id, &unknown, "english", false)?.problem,
        Some(AchievementsProblem::NotMatched)
    );
    svc.achievements(id, &unknown, "english", false)?;
    assert_eq!(
        calls(&unknown, "dorequest"),
        1,
        "an unknown hash is not asked again at once"
    );
    let hits = svc.ra_search(id, "sample quest", &unknown)?;
    assert_eq!(hits.first().map(|h| h.id), Some(1234));
    svc.ra_search(id, "another", &unknown)?;
    assert_eq!(calls(&unknown, "API_GetGameList"), 1, "the list is cached");
    svc.ra_match(id, Some(1234))?;
    let view = svc.achievements(id, &unknown, "english", false)?;
    assert_eq!(view.matched_by.as_deref(), Some("manual"));
    assert_eq!(view.set.map(|s| s.total()), Some(3));
    std::fs::write(roms.join("gb/Quest.gb"), rom(32768, 10))?;
    svc.scan(&NoProgress)?;
    let again = svc.achievements(id, &unknown, "english", true)?;
    assert_eq!(
        again.matched_by.as_deref(),
        Some("manual"),
        "a new hash keeps the match by hand"
    );
    svc.ra_match(id, None)?;
    assert_eq!(
        svc.achievements_badge(id)?,
        None,
        "dropping the match forgets the reading"
    );
    Ok(())
}

#[test]
fn a_session_reports_only_what_it_unlocked() -> Res {
    let (_dir, svc, _) = library()?;
    svc.set_ra_account(Some("Tester"), Some("abc123"))?;
    let id = id_of(&svc, "Quest")?;
    let before = site("ra/game_progress.json");
    assert!(
        svc.achievements_after_session(id, &before, "english")?
            .is_empty(),
        "the first reading is a baseline"
    );
    assert!(
        svc.achievements_after_session(id, &before, "english")?
            .is_empty(),
        "nothing changed"
    );
    let after = site("ra/game_progress_after.json");
    let news = svc.achievements_after_session(id, &after, "english")?;
    assert_eq!(news.len(), 1);
    assert_eq!((news[0].title.as_str(), news[0].points), ("The End", 50));
    assert!(
        svc.achievements_after_session(id, &after, "english")?
            .is_empty(),
        "announced once"
    );
    assert_eq!(svc.achievements_badge(id)?.as_deref(), Some("3/3"));
    Ok(())
}

#[test]
fn offline_shows_the_last_reading() -> Res {
    let (_dir, svc, _) = library()?;
    svc.set_ra_account(Some("Tester"), Some("abc123"))?;
    let id = id_of(&svc, "Quest")?;
    svc.achievements(id, &site("ra/game_progress.json"), "english", false)?;
    let down = site("ra/game_progress.json");
    down.register_status("API_GetGameInfoAndUserProgress", 500, "oops");
    let view = svc.achievements(id, &down, "english", true)?;
    assert_eq!(view.problem, Some(AchievementsProblem::Offline));
    assert_eq!(view.set.map(|s| s.total()), Some(3));
    Ok(())
}

#[test]
fn a_steam_game_reads_steam_with_the_users_key() -> Res {
    let (_dir, svc, _) = library()?;
    let id = id_of(&svc, "Hades")?;
    let http = MockHttpClient::new();
    http.register("GetSchemaForGame", &fixture("steam/schema.json"));
    http.register("GetPlayerAchievements", &fixture("steam/player.json"));
    assert_eq!(
        svc.achievements(id, &http, "english", false)?.problem,
        Some(AchievementsProblem::NoAccount)
    );
    svc.set_steam_account(
        Some("0123456789abcdef0123456789abcdef"),
        Some("76561198000000000"),
    )?;
    let view = svc.achievements(id, &http, "italian", false)?;
    let set = view.set.ok_or("no set")?;
    assert_eq!((set.total(), set.unlocked()), (3, 1));
    assert!(http
        .requested_urls()
        .iter()
        .all(|u| u.contains("appid=440")));
    assert_eq!(svc.achievements_badge(id)?.as_deref(), Some("1/3"));
    http.register(
        "GetPlayerAchievements",
        &fixture("steam/player_private.json"),
    );
    let private = svc.achievements(id, &http, "italian", true)?;
    assert_eq!(private.problem, Some(AchievementsProblem::PrivateProfile));
    Ok(())
}
