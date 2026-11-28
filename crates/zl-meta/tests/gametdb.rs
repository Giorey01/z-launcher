//! GameTDB without an account: the game id read from headers and containers (byte fixtures), the
//! dump read as a stream into the compact index, matching by id and by name, the language order
//! of the texts, and the cache over a mock transport. Cases are in `fixtures/gametdb/`.

use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

use serde_json::Value;
use zl_meta::{
    game_id_in, language_order, meta_xml_id, name_serial, sfo_serial, GameTdbCache, GameTdbDump,
    MetaError,
};
use zl_net::MockHttpClient;

/// Result type of the tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// The shared fixture folder.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/gametdb")
}

/// A JSON fixture.
fn json(file: &str) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        fixtures().join(file),
    )?)?)
}

/// The bytes of a hex string.
fn unhex(hex: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    (0..hex.len() / 2)
        .map(|i| Ok(u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)?))
        .collect()
}

/// The dump a header case is for.
fn dump_of(system: &str) -> Result<GameTdbDump, Box<dyn std::error::Error>> {
    Ok(match system {
        "disc" => GameTdbDump::Wii,
        "ds" => GameTdbDump::Ds,
        "n3ds" => GameTdbDump::N3ds,
        "wiiu" => GameTdbDump::WiiU,
        "ps3" => GameTdbDump::Ps3,
        other => return Err(format!("system {other}").into()),
    })
}

/// A file of `size` zero bytes with the segments of a case written into it.
fn buffer_of(case: &Value) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let size = usize::try_from(case["size"].as_u64().ok_or("size")?)?;
    let mut data = vec![0u8; size];
    for seg in case["segments"].as_array().ok_or("segments")? {
        let at = usize::try_from(seg["at"].as_u64().ok_or("at")?)?;
        let bytes = unhex(seg["hex"].as_str().ok_or("hex")?)?;
        data[at..at + bytes.len()].copy_from_slice(&bytes);
    }
    Ok(data)
}

/// Every header, container and cartridge of the table gives its id, or none.
#[test]
fn headers_give_the_game_id() -> TestResult {
    let table = json("headers.json")?;
    let cases = table["cases"].as_array().ok_or("cases")?;
    assert!(cases.len() >= 25);
    for case in cases {
        let dump = dump_of(case["system"].as_str().ok_or("system")?)?;
        let mut file = Cursor::new(buffer_of(case)?);
        let got = game_id_in(dump, &mut file);
        assert_eq!(got.as_deref(), case["id"].as_str(), "{}", case["name"]);
    }
    Ok(())
}

/// A `PARAM.SFO`, an installed Wii U `meta.xml` and a file name each give their serial or none.
#[test]
fn serials_come_from_sfo_xml_and_names() -> TestResult {
    let table = json("headers.json")?;
    for case in table["sfo"].as_array().ok_or("sfo")? {
        let bytes = unhex(case["hex"].as_str().ok_or("hex")?)?;
        let got = sfo_serial(&bytes);
        assert_eq!(got.as_deref(), case["id"].as_str(), "{}", case["name"]);
    }
    for case in table["meta_xml"].as_array().ok_or("xml")? {
        let got = meta_xml_id(case["xml"].as_str().ok_or("xml")?);
        assert_eq!(got.as_deref(), case["id"].as_str(), "{}", case["name"]);
    }
    for case in table["names"].as_array().ok_or("names")? {
        let got = name_serial(case["name"].as_str().ok_or("name")?);
        assert_eq!(got.as_deref(), case["serial"].as_str(), "{}", case["name"]);
    }
    Ok(())
}

/// The zip of a dump as the site serves it: one XML inside.
fn zip_of(stem: &str, xml: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let mut out = Cursor::new(Vec::new());
    let mut zip = zip::ZipWriter::new(&mut out);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file(format!("{stem}.xml"), options)?;
    zip.write_all(xml.as_bytes())?;
    zip.finish()?;
    Ok(out.into_inner())
}

/// A server with the dumps of the fixtures.
fn server() -> Result<MockHttpClient, Box<dyn std::error::Error>> {
    let http = MockHttpClient::new();
    for stem in ["wiitdb", "wiiutdb"] {
        let xml = std::fs::read_to_string(fixtures().join(format!("{stem}.xml")))?;
        http.register_bytes(&format!("gametdb.com/{stem}.zip"), &zip_of(stem, &xml)?);
    }
    Ok(http)
}

/// The dump a lookup case names.
fn dump_named(name: &str) -> Result<GameTdbDump, Box<dyn std::error::Error>> {
    match name {
        "wiitdb" => Ok(GameTdbDump::Wii),
        "wiiutdb" => Ok(GameTdbDump::WiiU),
        other => Err(format!("dump {other}").into()),
    }
}

/// Every lookup of the table (by id, by name, merged releases, language order) gives its answer.
#[test]
fn lookups_follow_the_table() -> TestResult {
    let http = server()?;
    let dir = tempfile::tempdir()?;
    let cache = GameTdbCache::new(&http, dir.path(), 1_000);
    for case in json("lookups.json")?["cases"].as_array().ok_or("cases")? {
        let name = &case["name"];
        let index = cache.index_for(dump_named(case["dump"].as_str().ok_or("dump")?)?)?;
        let names: Vec<String> = case["names"]
            .as_array()
            .ok_or("names")?
            .iter()
            .filter_map(|n| n.as_str().map(str::to_string))
            .collect();
        let found = index.find(case["id"].as_str(), &names)?;
        let expect = &case["expect"];
        let Some(entry) = found else {
            assert!(expect.is_null(), "{name}: nothing found");
            continue;
        };
        assert!(!expect.is_null(), "{name}: found {}", entry.id);
        let langs = language_order(case["languages"].as_str());
        assert_eq!(Some(entry.id.as_str()), expect["id"].as_str(), "{name}");
        assert_eq!(
            entry.title_in(&langs).as_deref(),
            expect["title"].as_str(),
            "{name}"
        );
        assert_eq!(
            entry.synopsis_in(&langs).as_deref(),
            expect["synopsis"].as_str(),
            "{name}"
        );
        assert_eq!(
            entry.release_date().as_deref(),
            expect["date"].as_str(),
            "{name}"
        );
        assert_eq!(
            entry.genre_text().as_deref(),
            expect["genres"].as_str(),
            "{name}"
        );
        assert_eq!(
            entry.players.map(u64::from),
            expect["players"].as_u64(),
            "{name}"
        );
    }
    Ok(())
}

/// The order of languages is Italian, the app's, then English, with no repeats.
#[test]
fn languages_are_italian_then_the_app_then_english() {
    assert_eq!(language_order(Some("de")), ["IT", "DE", "EN"]);
    assert_eq!(language_order(Some("it")), ["IT", "EN"]);
    assert_eq!(language_order(Some("pt-BR")), ["IT", "PT", "EN"]);
    assert_eq!(language_order(Some("zh")), ["IT", "ZHCN", "EN"]);
    assert_eq!(language_order(None), ["IT", "EN"]);
}

/// A dump is downloaded once per period and only when asked; a stale index stands in when the
/// download fails, and with no index and no network the error says so.
#[test]
fn the_dump_is_downloaded_once_per_period() -> TestResult {
    let http = server()?;
    let dir = tempfile::tempdir()?;
    let period = zl_config::gametdb::GAMETDB_REFRESH_SECS;
    GameTdbCache::new(&http, dir.path(), 10).index_for(GameTdbDump::Wii)?;
    GameTdbCache::new(&http, dir.path(), 10 + period - 1).index_for(GameTdbDump::Wii)?;
    let urls = http.requested_urls();
    assert_eq!(urls.len(), 1, "{urls:?}");
    assert!(
        urls[0].ends_with("https://www.gametdb.com/wiitdb.zip") || urls[0].ends_with("/wiitdb.zip")
    );
    assert!(
        !dir.path().join("wiitdb.zip").exists(),
        "the zip is deleted"
    );

    let down = MockHttpClient::new();
    down.register_status("gametdb.com", 503, "");
    let old = GameTdbCache::new(&down, dir.path(), 10 + period).index_for(GameTdbDump::Wii)?;
    assert_eq!(old.fetched_at, 10, "the old index stands in");
    let empty = tempfile::tempdir()?;
    let failed = GameTdbCache::new(&down, empty.path(), 10).index_for(GameTdbDump::Wii);
    assert!(matches!(failed, Err(MetaError::Network(_))));
    Ok(())
}

/// A zip with no usable XML builds no index and leaves nothing behind.
#[test]
fn a_broken_dump_leaves_nothing() -> TestResult {
    let http = MockHttpClient::new();
    http.register_bytes(
        "gametdb.com/wiitdb.zip",
        &zip_of("wiitdb", "<datafile></datafile>")?,
    );
    let dir = tempfile::tempdir()?;
    let got = GameTdbCache::new(&http, dir.path(), 1).index_for(GameTdbDump::Wii);
    assert!(matches!(got, Err(MetaError::Parse(_))));
    assert!(!dir.path().join("wiitdb.sqlite").exists());
    http.register_bytes("gametdb.com/wiitdb.zip", b"not a zip at all");
    let got = GameTdbCache::new(&http, dir.path(), 1).index_for(GameTdbDump::Wii);
    assert!(matches!(got, Err(MetaError::Parse(_))));
    Ok(())
}

/// Each platform of the launcher has the dump the layout says, and only those.
#[test]
fn platforms_map_to_dumps() {
    let stems: Vec<_> = ["gc", "wii", "wiiu", "nds", "n3ds", "ps3", "switch", "snes"]
        .iter()
        .map(|p| GameTdbDump::of_platform(p).map(GameTdbDump::stem))
        .collect();
    let want = [
        Some("wiitdb"),
        Some("wiitdb"),
        Some("wiiutdb"),
        Some("dstdb"),
        Some("3dstdb"),
        Some("ps3tdb"),
        None,
        None,
    ];
    assert_eq!(stems, want);
}
