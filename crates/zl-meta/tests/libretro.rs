//! libretro-database: the parser on the files of `fixtures/libretro/`, the lookup by digest, the
//! disk cache and its refresh policy, and the whole source over a mock transport.

use std::path::Path;

use zl_config::libretro as cfg;
use zl_meta::sources::libretro::cache::{dat_url, DatCache};
use zl_meta::sources::libretro::dat::{parse_dat, DatError};
use zl_meta::sources::libretro::systems::{known_platforms, system_of};
use zl_meta::sources::libretro::{Index, LibretroDb, NameMatch, RomKey};
use zl_meta::MetaError;
use zl_net::MockHttpClient;

/// Result type of the tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A fixture file of `fixtures/libretro/`.
fn fixture(name: &str) -> Result<String, Box<dyn std::error::Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/libretro")
        .join(name);
    Ok(std::fs::read_to_string(path)?)
}

/// Registers the five Game Boy fixture files on `http`.
fn register_gb(http: &MockHttpClient) -> TestResult {
    http.register(
        &dat_url("metadat/no-intro/Nintendo - Game Boy"),
        &fixture("no-intro-gb.dat")?,
    );
    for (folder, file) in [
        ("genre", "genre-gb.dat"),
        ("developer", "developer-gb.dat"),
        ("publisher", "publisher-gb.dat"),
        ("releaseyear", "releaseyear-gb.dat"),
    ] {
        let url = dat_url(&format!("metadat/{folder}/Nintendo - Game Boy"));
        http.register(&url, &fixture(file)?);
    }
    Ok(())
}

/// Header, games, roms, lower-cased digests, escapes and skipped blocks are read.
#[test]
fn parses_the_fixture() -> TestResult {
    let dat = parse_dat(&fixture("no-intro-gb.dat")?)?;
    assert_eq!(
        dat.header[0],
        ("name".to_string(), "Nintendo - Game Boy".to_string())
    );
    assert_eq!(dat.games.len(), 4);
    let tetris = &dat.games[0];
    assert_eq!(tetris.field("name"), Some("Tetris (World) (Rev 1)"));
    assert_eq!(tetris.roms[0].size, Some(32768));
    assert_eq!(tetris.roms[0].crc.as_deref(), Some("46df91ad"));
    assert_eq!(
        tetris.roms[0].sha1.as_deref(),
        Some("74ecc7fd2fba4cd6ad1f6a8e8a1cc6b1a2e1d5f0")
    );
    assert_eq!(dat.games[1].field("name"), Some("Quote \"Quest\" (USA)"));
    assert_eq!(dat.games[1].roms[0].name, "Quote \"Quest\" (USA).gb");
    assert_eq!(
        dat.games[2].field("name"),
        Some("Back\\Slash (Japan) (En,Ja)")
    );
    // Two roms, and the unknown `release` block is skipped without breaking the game.
    assert_eq!(dat.games[3].roms.len(), 2);
    assert_eq!(dat.games[3].roms[1].md5, None);
    Ok(())
}

/// Real-world shapes: BOM, one-line blocks, a serial on the rom, a digest of the wrong length.
#[test]
fn parses_loose_shapes() -> TestResult {
    let text =
        "\u{feff}game ( name \"A\" rom ( name \"a.bin\" size 5 crc 12 md5 zz serial \"S-1\" ) )";
    let dat = parse_dat(text)?;
    let rom = &dat.games[0].roms[0];
    assert_eq!(rom.serial.as_deref(), Some("S-1"));
    assert_eq!((rom.crc.as_deref(), rom.md5.as_deref()), (None, None));
    assert!(parse_dat("")?.games.is_empty());
    Ok(())
}

/// Broken files are errors with a stable code and the line.
#[test]
fn rejects_broken_files() {
    assert_eq!(
        parse_dat("game (\n name \"open"),
        Err(DatError::UnterminatedString { line: 2 })
    );
    assert_eq!(
        parse_dat("game (\n name \"x\""),
        Err(DatError::Unbalanced { line: 1 })
    );
    assert_eq!(
        parse_dat("game ( name )"),
        Err(DatError::Unexpected { line: 1 })
    );
    assert_eq!(parse_dat(")"), Err(DatError::Unbalanced { line: 1 }));
    assert_eq!(DatError::Unbalanced { line: 3 }.code(), "dat_unbalanced");
}

/// Dat file addresses encode spaces and keep the folders.
#[test]
fn url_is_encoded() {
    assert_eq!(
        dat_url("metadat/redump/Sony - PlayStation"),
        format!(
            "{}/metadat/redump/Sony%20-%20PlayStation.dat",
            cfg::LIBRETRO_RAW_BASE
        )
    );
}

/// Every platform of the table exists in the launcher's platform list, and has a hash dat.
#[test]
fn table_ids_are_real_platforms() -> TestResult {
    let db = zl_platforms::PlatformDb::embedded()?;
    for id in known_platforms() {
        assert!(db.platform(id).is_some(), "{id} is not a platform");
        let system = system_of(id).ok_or("system")?;
        assert!(!system.hash_dats.is_empty(), "{id}");
        assert_eq!(system.platform, id);
    }
    assert!(system_of("windows").is_none());
    Ok(())
}

/// The source finds a game by SHA1, MD5 and CRC32 with size, in that order, and fills the fields
/// from the per-field files.
#[test]
fn index_matches_by_digest_order() -> TestResult {
    let http = MockHttpClient::new();
    register_gb(&http)?;
    let dir = tempfile::tempdir()?;
    let db = LibretroDb::new(&http, dir.path(), 1_000);
    let index = db.index_for("gb")?.ok_or("index")?;
    assert_eq!(index.len(), 4);
    let sha1 = RomKey {
        sha1: Some("74ecc7fd2fba4cd6ad1f6a8e8a1cc6b1a2e1d5f0".into()),
        ..RomKey::default()
    };
    let hit = index.find(&[sha1]).ok_or("sha1 match")?;
    assert_eq!(hit.title, "Tetris (World) (Rev 1)");
    assert_eq!(hit.year.as_deref(), Some("1989"));
    assert_eq!(hit.developer.as_deref(), Some("Bullet-Proof Software"));
    assert_eq!(hit.publisher.as_deref(), Some("Nintendo"));
    assert_eq!(hit.genre.as_deref(), Some("Puzzle"));
    // A wrong SHA1 does not stop the MD5 of the same file from matching.
    let md5 = RomKey {
        md5: Some("00112233445566778899aabbccddeeff".into()),
        ..RomKey::default()
    };
    assert_eq!(
        index.find(&[md5]).map(|e| e.title.as_str()),
        Some("Quote \"Quest\" (USA)")
    );
    // CRC32 needs the size to agree; the second rom of a game carries the game's fields.
    let crc = |size| RomKey {
        crc32: Some("33333333".into()),
        size,
        ..RomKey::default()
    };
    assert!(index.find(&[crc(1)]).is_none());
    assert!(index.find(&[crc(0)]).is_none());
    let two = index.find(&[crc(4096)]).ok_or("crc match")?;
    assert_eq!(two.title, "Two Parts (Europe)");
    assert_eq!(two.genre.as_deref(), Some("Adventure"));
    assert_eq!(two.year, None);
    assert!(index.find(&[]).is_none());
    Ok(())
}

/// A platform libretro does not cover has no index, and asks nothing of the network.
#[test]
fn uncovered_platform_is_none() -> TestResult {
    let http = MockHttpClient::new();
    let dir = tempfile::tempdir()?;
    let db = LibretroDb::new(&http, dir.path(), 0);
    assert!(db.index_for("windows")?.is_none());
    assert!(http.requested_urls().is_empty());
    Ok(())
}

/// Files are downloaded once, reused while young, and fetched again after the refresh period.
#[test]
fn cache_refresh_policy() -> TestResult {
    let http = MockHttpClient::new();
    register_gb(&http)?;
    let dir = tempfile::tempdir()?;
    LibretroDb::new(&http, dir.path(), 1_000).index_for("gb")?;
    assert_eq!(http.requested_urls().len(), 5);
    let soon = 1_000 + cfg::LIBRETRO_REFRESH_SECS - 1;
    let again = LibretroDb::new(&http, dir.path(), soon)
        .index_for("gb")?
        .ok_or("index")?;
    assert_eq!(
        http.requested_urls().len(),
        5,
        "young files are not fetched again"
    );
    assert_eq!(again.fetched_at, 1_000);
    let later = 1_000 + cfg::LIBRETRO_REFRESH_SECS;
    let fresh = LibretroDb::new(&http, dir.path(), later)
        .index_for("gb")?
        .ok_or("index")?;
    assert_eq!(http.requested_urls().len(), 10);
    assert_eq!(fresh.fetched_at, later);
    Ok(())
}

/// A missing file is remembered and not asked again; an old copy stands in when offline; with
/// nothing on disk, offline is an error and not "no data".
#[test]
fn cache_missing_and_offline() -> TestResult {
    let http = MockHttpClient::new();
    let dir = tempfile::tempdir()?;
    let cache = DatCache::new(&http, dir.path(), 10);
    let gone = cache.fetch("metadat/genre/Nowhere")?;
    assert!(gone.dat.is_none());
    cache.fetch("metadat/genre/Nowhere")?;
    assert_eq!(http.requested_urls().len(), 1);

    http.register_status(&dat_url("metadat/redump/Down"), 503, "");
    assert!(matches!(
        cache.fetch("metadat/redump/Down"),
        Err(MetaError::Network(_))
    ));
    http.register(&dat_url("metadat/redump/Up"), &fixture("genre-gb.dat")?);
    cache.fetch("metadat/redump/Up")?;
    http.register_status(&dat_url("metadat/redump/Up"), 503, "");
    let old = DatCache::new(&http, dir.path(), 10 + cfg::LIBRETRO_REFRESH_SECS + 5)
        .fetch("metadat/redump/Up")?;
    assert_eq!(old.fetched_at, 10);
    assert_eq!(old.dat.ok_or("old copy")?.games.len(), 2);
    Ok(())
}

/// A truncated download is an error and is never saved.
#[test]
fn broken_download_is_not_cached() -> TestResult {
    let http = MockHttpClient::new();
    http.register(&dat_url("metadat/redump/Cut"), "game (\n name \"x");
    let dir = tempfile::tempdir()?;
    let cache = DatCache::new(&http, dir.path(), 1);
    assert!(matches!(
        cache.fetch("metadat/redump/Cut"),
        Err(MetaError::Parse(code)) if code == "dat_unterminated_string"
    ));
    assert!(!dir.path().join("metadat/redump/Cut.dat").exists());
    Ok(())
}

/// Every case of `names-cases.tsv` against the games of `names.dat`: the name of a file picks
/// the expected catalogue game, or says why none.
#[test]
fn names_cases_from_the_fixture() -> TestResult {
    let dat = parse_dat(&fixture("names.dat")?)?;
    let index = Index::build(&[dat], &[], 0);
    let mut seen = 0;
    for line in fixture("names-cases.tsv")?.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let (name, expected) = line.split_once('\t').ok_or("case without a tab")?;
        let got = match index.find_by_name(name) {
            NameMatch::Found(entry) => entry.title.clone(),
            other => format!("!{}", other.code()),
        };
        assert_eq!(got, expected, "name {name:?}");
        seen += 1;
    }
    assert_eq!(seen, 18);
    Ok(())
}

/// Several names of one game: the first single answer wins, an ambiguous one does not hide a
/// later match, and with none the outcome is ambiguous when any name was.
#[test]
fn names_are_tried_in_order() -> TestResult {
    let index = Index::build(&[parse_dat(&fixture("names.dat")?)?], &[], 0);
    let names = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let found = index.find_by_names(&names(&["Twin Peaks (USA)", "Super Game (USA)"]));
    assert!(matches!(found, NameMatch::Found(e) if e.title == "Super Game (USA)"));
    let none = index.find_by_names(&names(&["Nothing", "Twin Peaks (USA)"]));
    assert_eq!(none.code(), "name_ambiguous");
    assert_eq!(index.find_by_names(&names(&[])).code(), "name_not_found");
    Ok(())
}

/// The folder a platform has in libretro-thumbnails is the name of its catalogue, without the
/// mark of the download catalogues.
#[test]
fn thumbnails_folder_is_the_catalogue_name() {
    let name = |platform: &str| system_of(platform).map(|s| s.thumbnails_name());
    assert_eq!(name("gb"), Some("Nintendo - Game Boy"));
    assert_eq!(name("psx"), Some("Sony - PlayStation"));
    assert_eq!(name("wiiu"), Some("Nintendo - Wii U"));
    assert_eq!(name("switch"), None);
}
