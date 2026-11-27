//! Filling metadata from libretro-database over a mock transport: matching by the digests the
//! hashing stored, protected and already filled fields, remembered answers, refresh, offline.

use std::error::Error;
use std::path::Path;

use zl_config::libretro as cfg;
use zl_core::{MetaTrigger, ScrapeProgress, ScrapeStop, ScrapeTarget, Service};
use zl_library::NoProgress;
use zl_meta::sources::libretro::cache::dat_url;
use zl_net::MockHttpClient;

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// A time well after the hashing of the test, Unix seconds.
const T0: i64 = 4_000_000_000;

/// Never cancels.
struct Go;

impl ScrapeProgress for Go {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        false
    }
}

/// Cancels at once.
struct Stop;

impl ScrapeProgress for Stop {
    fn on_game(&self, _done: u32, _total: u32) {}
    fn is_cancelled(&self) -> bool {
        true
    }
}

/// Three Game Boy games, scanned and hashed: two the catalogue will know, one it will not.
fn library(dir: &Path) -> Result<Service, Box<dyn Error>> {
    let gb = dir.join("roms/gb");
    std::fs::create_dir_all(&gb)?;
    std::fs::write(gb.join("Quest.gb"), b"quest-rom-bytes")?;
    std::fs::write(gb.join("Blocks.gb"), b"blocks-rom-bytes")?;
    std::fs::write(gb.join("Mystery.gb"), b"mystery-rom-bytes")?;
    let svc = Service::open(&dir.join("data"))?;
    svc.add_root(&dir.join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    svc.hash_pending(None)?;
    Ok(svc)
}

/// The id of the game whose file is `file`.
fn id_of(svc: &Service, file: &str) -> Result<i64, Box<dyn Error>> {
    let games = svc.games(None)?;
    let found = games.iter().find(|g| g.title.starts_with(file));
    Ok(found.ok_or("game")?.id)
}

/// The stored SHA1 of a game's file.
fn sha1_of(svc: &Service, id: i64) -> Result<String, Box<dyn Error>> {
    let rows = svc.game_hashes(id)?;
    Ok(rows[0].sha1.clone().ok_or("sha1")?)
}

/// A mock that serves a Game Boy catalogue listing Quest (matched by SHA1) and Blocks (matched
/// by CRC32 and size only), with per-field files for both.
fn catalogue(svc: &Service) -> Result<MockHttpClient, Box<dyn Error>> {
    let quest = sha1_of(svc, id_of(svc, "Quest")?)?;
    let blocks = &svc.game_hashes(id_of(svc, "Blocks")?)?[0];
    let crc = blocks.crc32.clone().ok_or("crc")?;
    let main = format!(
        "clrmamepro (\n\tname \"Nintendo - Game Boy\"\n)\n\
         game (\n\tname \"Quest of \\\"Blocks\\\" (USA)\"\n\trom ( name \"q.gb\" size 15 crc 00000001 sha1 {quest} )\n)\n\
         game (\n\tname \"Block Party (Europe)\"\n\trom ( name \"b.gb\" size {} crc {crc} )\n)\n",
        blocks.size
    );
    let field = |key: &str, a: &str, b: &str| {
        format!(
            "game (\n\tcomment \"x\"\n\t{key} \"{a}\"\n\trom ( crc 00000001 )\n)\n\
             game (\n\tcomment \"y\"\n\t{key} \"{b}\"\n\trom ( crc {crc} )\n)\n"
        )
    };
    let http = MockHttpClient::new();
    http.register(&dat_url("metadat/no-intro/Nintendo - Game Boy"), &main);
    http.register(
        &dat_url("metadat/genre/Nintendo - Game Boy"),
        &field("genre", "RPG", "Party"),
    );
    http.register(
        &dat_url("metadat/developer/Nintendo - Game Boy"),
        &field("developer", "Dev A", "Dev B"),
    );
    http.register(
        &dat_url("metadat/publisher/Nintendo - Game Boy"),
        &field("publisher", "Pub A", "Pub B"),
    );
    http.register(
        &dat_url("metadat/releaseyear/Nintendo - Game Boy"),
        &field("releaseyear", "1991", "1992"),
    );
    Ok(http)
}

/// Known games get the catalogue's name and fields; the unknown one is counted, and nothing
/// the user edited or another source filled is replaced.
#[test]
fn fills_empty_unprotected_fields() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = catalogue(&svc)?;
    let quest = id_of(&svc, "Quest")?;
    let blocks = id_of(&svc, "Blocks")?;
    svc.set_game_override(quest, zl_db::MetaField::Developer, "Mine")?;
    svc.set_game_title(blocks, Some("My Title"))?;
    let xml = dir.path().join("gamelist.xml");
    std::fs::write(
        &xml,
        "<gameList><game><path>./Blocks.gb</path><name>x</name><publisher>ES Pub</publisher></game></gameList>",
    )?;
    svc.import_esde_gamelist(&xml.to_string_lossy())?;

    let report = svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Go, T0)?;
    assert_eq!((report.games, report.matched, report.not_found), (3, 2, 1));
    // Quest: name, year, publisher, genre (developer is the user's); Blocks: year, developer,
    // genre (name is the user's, publisher came from ES-DE).
    assert_eq!(report.filled, 4 + 3);
    let q = svc.game_details(quest)?;
    assert_eq!(q.display_title, "Quest of \"Blocks\"");
    assert_eq!(q.release_date.as_deref(), Some("1991"));
    assert_eq!(q.developer.as_deref(), Some("Mine"));
    assert_eq!(q.publisher.as_deref(), Some("Pub A"));
    assert_eq!(q.genres.as_deref(), Some("RPG"));
    let b = svc.game_details(blocks)?;
    assert_eq!(b.display_title, "My Title");
    assert_eq!(b.publisher.as_deref(), Some("ES Pub"));
    assert_eq!(b.developer.as_deref(), Some("Dev B"));
    Ok(())
}

/// A second run asks nothing: the answers, "no match" included, are remembered. The unknown game
/// is asked again once the dat files are refreshed, and a changed file is asked again.
#[test]
fn answers_are_remembered_until_something_changes() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = catalogue(&svc)?;
    svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Go, T0)?;
    let asked = http.requested_urls().len();
    assert_eq!(asked, 5);

    let again = svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Go, T0 + 10)?;
    assert_eq!((again.skipped, again.matched, again.not_found), (3, 0, 0));
    assert_eq!(http.requested_urls().len(), asked);

    let later = T0 + cfg::LIBRETRO_REFRESH_SECS;
    let refreshed = svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Go, later)?;
    assert_eq!(http.requested_urls().len(), asked * 2, "dats are refreshed");
    assert_eq!((refreshed.not_found, refreshed.skipped), (1, 2));
    Ok(())
}

/// Offline with nothing on disk records nothing: a later run, online, matches.
#[test]
fn offline_is_not_a_no_match() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let offline = MockHttpClient::new();
    offline.register_status("libretro-database", 503, "");
    let report = svc.fill_from_libretro_at(&ScrapeTarget::All, &offline, &Go, T0)?;
    assert_eq!(
        (report.failed_platforms, report.not_found, report.matched),
        (1, 0, 0)
    );
    let online = catalogue(&svc)?;
    let report = svc.fill_from_libretro_at(&ScrapeTarget::All, &online, &Go, T0 + 1)?;
    assert_eq!(
        (report.matched, report.not_found, report.skipped),
        (2, 1, 0)
    );
    Ok(())
}

/// Games without digests are left for after the hashing, platforms libretro does not cover cost
/// no request, and a cancel stops before the first game.
#[test]
fn unhashed_uncovered_and_cancelled() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let pc = dir.path().join("roms/windows");
    std::fs::create_dir_all(&pc)?;
    std::fs::write(pc.join("Game.exe"), b"exe")?;
    std::fs::write(dir.path().join("roms/gb/New.gb"), b"new-rom")?;
    svc.scan(&NoProgress)?;
    let http = catalogue(&svc)?;
    let report = svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Stop, T0)?;
    assert_eq!(report.stopped, Some(ScrapeStop::Cancelled));
    assert_eq!(report.matched, 0);
    let report = svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Go, T0)?;
    assert_eq!(report.unhashed, 1);
    assert_eq!(report.matched, 2);
    assert!(http
        .requested_urls()
        .iter()
        .all(|u| u.contains("Game%20Boy")));
    Ok(())
}

/// A game no digest matches is found by its file name when that is unambiguous: same fields
/// and protection as a digest match, counted apart; an ambiguous name is not taken.
#[test]
fn name_fallback_when_no_digest_matches() -> Res {
    let dir = tempfile::tempdir()?;
    let gb = dir.path().join("roms/gb");
    std::fs::create_dir_all(&gb)?;
    for file in ["Mystery Tale (Europe) (En,Fr).gb", "Twin Peaks (USA).gb"] {
        std::fs::write(gb.join(file), file.as_bytes())?;
    }
    let svc = Service::open(&dir.path().join("data"))?;
    svc.add_root(&dir.path().join("roms").to_string_lossy(), None)?;
    svc.scan(&NoProgress)?;
    svc.hash_pending(None)?;
    let main = "game (\n\tname \"Mystery Tale (USA)\"\n\trom ( name \"m.gb\" size 9 crc 0000AAAA )\n)\n\
                game (\n\tname \"Mystery Tale (Europe)\"\n\trom ( name \"m.gb\" size 9 crc 0000BBBB )\n)\n\
                game (\n\tname \"Twin Peaks (USA) (Rev 1)\"\n\trom ( name \"t.gb\" size 9 crc 0000CCCC )\n)\n\
                game (\n\tname \"Twin Peaks (USA) (Rev 2)\"\n\trom ( name \"t.gb\" size 9 crc 0000DDDD )\n)\n";
    let field = |key: &str| format!("game (\n\t{key} \"From dat\"\n\trom ( crc 0000BBBB )\n)\n");
    let http = MockHttpClient::new();
    http.register(&dat_url("metadat/no-intro/Nintendo - Game Boy"), main);
    http.register(
        &dat_url("metadat/developer/Nintendo - Game Boy"),
        &field("developer"),
    );
    http.register(
        &dat_url("metadat/genre/Nintendo - Game Boy"),
        &field("genre"),
    );
    http.register(
        &dat_url("metadat/publisher/Nintendo - Game Boy"),
        &field("publisher"),
    );
    http.register(
        &dat_url("metadat/releaseyear/Nintendo - Game Boy"),
        &field("releaseyear"),
    );
    let mystery = id_of(&svc, "Mystery")?;
    svc.set_game_override(mystery, zl_db::MetaField::Developer, "Mine")?;

    let report = svc.fill_from_libretro_at(&ScrapeTarget::All, &http, &Go, T0)?;
    assert_eq!((report.matched, report.by_name), (1, 1));
    assert_eq!((report.ambiguous, report.not_found), (1, 1));
    let d = svc.game_details(mystery)?;
    assert_eq!(d.display_title, "Mystery Tale");
    assert_eq!(d.developer.as_deref(), Some("Mine"));
    assert_eq!(d.genres.as_deref(), Some("From dat"));
    Ok(())
}

/// The automatic after-hashing run leaves a remembered "no match" alone; the user's "Run now"
/// asks again.
#[test]
fn manual_run_retries_no_matches() -> Res {
    let dir = tempfile::tempdir()?;
    let svc = library(dir.path())?;
    let http = catalogue(&svc)?;
    let run = |trigger: &MetaTrigger| svc.run_metadata(trigger, true, &http, &Go);
    let libretro = |r: &zl_core::MetaReport| {
        r.sources
            .iter()
            .find(|s| s.source == zl_db::ScraperSource::LibretroDb)
            .map(|s| s.not_found)
    };
    assert_eq!(libretro(&run(&MetaTrigger::AfterHashing)?), Some(1));
    assert_eq!(libretro(&run(&MetaTrigger::AfterHashing)?), Some(0));
    assert_eq!(
        libretro(&run(&MetaTrigger::Manual(ScrapeTarget::All))?),
        Some(1)
    );
    Ok(())
}
