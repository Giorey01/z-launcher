//! Switch metadata without an account: the matching rules, titledb read as a stream into the
//! compact index, its refresh and language fallback over a mock transport, and the Nintendo of
//! Europe search. The cases are in `fixtures/titledb/` and `fixtures/nintendo-eu/`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use zl_meta::matching::{is_release_tail, starts_other_game};
use zl_meta::sources::switch::index::build_index;
use zl_meta::sources::switch::titledb::read_games;
use zl_meta::{
    file_for_language, pick_entry, Matcher, MatcherOptions, MetaError, NintendoEu, SwitchGame,
    SwitchIndex, TitledbCache,
};
use zl_net::{HttpClient, HttpError, MockHttpClient};

/// Result type of the tests.
type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A fixture folder of the repository.
fn fixtures(folder: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(folder)
}

/// A JSON fixture.
fn json(folder: &str, file: &str) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        fixtures(folder).join(file),
    )?)?)
}

/// The text of a fixture file.
fn text(folder: &str, file: &str) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::read_to_string(fixtures(folder).join(file))?)
}

/// The strings of a JSON array.
fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The raw address of a titledb file.
fn url_of(file: &str) -> String {
    format!("https://raw.githubusercontent.com/blawar/titledb/master/{file}")
}

/// Every matching case of the shared table gives its answer.
#[test]
fn matcher_follows_the_table() -> TestResult {
    let rules = json("titledb", "match-rules.json")?;
    for case in rules["matcherCases"].as_array().ok_or("cases")? {
        let options = MatcherOptions {
            subtitle_only: case["subtitleOnly"].as_bool().unwrap_or(false),
            exact: case["exact"].as_bool().unwrap_or(false),
            fold_apostrophes: case["foldApostrophes"].as_bool().unwrap_or(false),
        };
        let items = strings(&case["items"]).into_iter().map(|n| (n.clone(), n));
        let matcher = Matcher::new(items, |_, _| false, options);
        for query in case["queries"].as_array().ok_or("queries")? {
            let name = query[0].as_str().ok_or("name")?;
            let expected = query[1].as_str();
            let got = matcher.find(name).map(String::as_str);
            assert_eq!(got, expected, "{}: {name}", case["name"]);
        }
    }
    Ok(())
}

/// The words a longer title adds say whether they start another game.
#[test]
fn other_game_rest_follows_the_table() -> TestResult {
    let rules = json("titledb", "match-rules.json")?;
    for row in rules["otherGameRest"].as_array().ok_or("rows")? {
        let rest = row[0].as_str().ok_or("rest")?;
        assert_eq!(
            starts_other_game(rest),
            row[1].as_bool().ok_or("flag")?,
            "{rest:?}"
        );
    }
    assert!(is_release_tail("europe v1 1"));
    assert!(is_release_tail("disc 1 of 4"));
    assert!(!is_release_tail("heroes"));
    assert!(!is_release_tail("2"));
    Ok(())
}

/// The stream gives the base games only, with the fields cleaned and the images checked.
#[test]
fn base_games_are_read_from_the_stream() -> TestResult {
    let expected = json("titledb", "lookups.json")?;
    let file = std::fs::File::open(fixtures("titledb").join("US.en.json"))?;
    let mut games: Vec<SwitchGame> = Vec::new();
    let count = read_games(file, |g| {
        games.push(g);
        Ok(())
    })?;
    let ids: Vec<&str> = games.iter().map(|g| g.title_id.as_str()).collect();
    assert_eq!(ids, strings(&expected["baseIds"]));
    assert_eq!(count, games.len());
    let zelda = &games[0];
    let want = &expected["zelda"];
    assert_eq!(Some(zelda.title.as_str()), want["title"].as_str());
    assert_eq!(zelda.publisher.as_deref(), want["publisher"].as_str());
    assert_eq!(zelda.developer.as_deref(), want["developer"].as_str());
    assert_eq!(zelda.released.as_deref(), want["released"].as_str());
    assert_eq!(zelda.genres, strings(&want["genres"]));
    assert_eq!(zelda.players, want["players"].as_u64().map(|n| n as u32));
    assert_eq!(zelda.description.as_deref(), want["description"].as_str());
    assert_eq!(zelda.icon.as_deref(), want["icon"].as_str());
    assert_eq!(zelda.banner.as_deref(), want["banner"].as_str());
    assert_eq!(zelda.screenshots, strings(&want["screenshots"]));
    let knight = &games[1];
    let want = &expected["hollowKnight"];
    assert_eq!(knight.released.as_deref(), want["released"].as_str());
    assert_eq!(knight.description, None, "a blank description is none");
    assert_eq!(knight.icon, None, "an address that is not HTTPS is dropped");
    assert_eq!(games[2].released, None, "a zero date is none");
    Ok(())
}

/// A document that is not an object of titles is a parse error, not a panic or an empty index.
#[test]
fn a_broken_document_is_an_error() {
    for bad in ["", "[1, 2]", "{\"a\": ", "{\"a\": {\"id\": 5}}", "not json"] {
        let got = read_games(bad.as_bytes(), |_| Ok(()));
        assert!(matches!(got, Err(MetaError::Parse(_))), "{bad:?}");
    }
}

/// An index built from the file answers by title id and by name, as the table says.
#[test]
fn the_index_finds_games() -> TestResult {
    let dir = tempfile::tempdir()?;
    let dest = dir.path().join("US.en.json.sqlite");
    let built = build_index(&fixtures("titledb").join("US.en.json"), &dest, 1_000)?;
    assert_eq!(built, 6);
    let index = SwitchIndex::open(&dest)?;
    assert_eq!(index.fetched_at, 1_000);
    assert_eq!(index.name_count(), 5, "the two Celeste share a name");
    for case in json("titledb", "lookups.json")?["lookups"]
        .as_array()
        .ok_or("lookups")?
    {
        let title_id = case["titleId"].as_str();
        let names = strings(&case["names"]);
        let found = index.find(title_id, &names)?;
        let got = found.as_ref().map(|g| g.title_id.as_str());
        assert_eq!(got, case["expect"].as_str(), "{}", case["name"]);
    }
    Ok(())
}

/// A file that fails half way leaves no index behind.
#[test]
fn a_failed_build_leaves_nothing() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = dir.path().join("bad.json");
    std::fs::write(
        &raw,
        "{\"1\": {\"id\": \"0100633007D48000\", \"name\": \"A\"}, \"2\": ",
    )?;
    let dest = dir.path().join("bad.json.sqlite");
    assert!(build_index(&raw, &dest, 5).is_err());
    assert!(!dest.exists());
    assert!(!dir.path().join("bad.json.sqlite.part").exists());
    Ok(())
}

/// A big file is read as it comes: tens of thousands of titles go through the index.
#[test]
fn a_big_file_goes_through() -> TestResult {
    let dir = tempfile::tempdir()?;
    let raw = dir.path().join("big.json");
    let mut body = String::from("{");
    let total = 30_000u64;
    for n in 0..total {
        let sep = if n == 0 { "" } else { "," };
        let id = 0x0100_0000_0000_0000u64 + (n << 12);
        body.push_str(&format!(
            "{sep}\"{n}\":{{\"id\":\"{id:016X}\",\"name\":\"Game number {n}\",\"description\":\"{}\"}}",
            "x".repeat(200)
        ));
    }
    body.push('}');
    std::fs::write(&raw, body)?;
    let dest = dir.path().join("big.json.sqlite");
    assert_eq!(build_index(&raw, &dest, 7)?, total as usize);
    let index = SwitchIndex::open(&dest)?;
    let found = index.find(Some("0100000000000000"), &[])?.ok_or("first")?;
    assert_eq!(found.title, "Game number 0");
    Ok(())
}

/// The app language chooses the file, English when there is none.
#[test]
fn language_chooses_the_file() -> TestResult {
    for row in json("titledb", "lookups.json")?["languages"]
        .as_array()
        .ok_or("rows")?
    {
        let language = row[0].as_str().ok_or("language")?;
        assert_eq!(
            Some(file_for_language(language)),
            row[1].as_str(),
            "{language:?}"
        );
    }
    Ok(())
}

/// A mock that serves the fixtures as the raw files of the repository.
fn titledb_mock() -> TestResult2 {
    let mock = MockHttpClient::new();
    mock.register(&url_of("US.en.json"), &text("titledb", "US.en.json")?);
    mock.register(&url_of("IT.it.json"), &text("titledb", "IT.it.json")?);
    Ok(mock)
}

/// Result of building the mock.
type TestResult2 = Result<MockHttpClient, Box<dyn std::error::Error>>;

/// The language file is downloaded once, kept as an index, and the download is deleted.
#[test]
fn the_catalogue_is_downloaded_once_per_period() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mock = titledb_mock()?;
    let period = zl_config::switch::TITLEDB_REFRESH_SECS;
    let index = TitledbCache::new(&mock, dir.path(), 1_000).index_for("it")?;
    let zelda = index.by_id("01007EF00011E000")?.ok_or("zelda")?;
    assert_eq!(
        zelda.genres,
        vec!["Azione".to_string(), "Avventura".to_string()]
    );
    assert!(
        !dir.path().join("IT.it.json").exists(),
        "the big file is not kept"
    );
    let again = TitledbCache::new(&mock, dir.path(), 1_000 + period - 1).index_for("it")?;
    assert_eq!(again.fetched_at, 1_000);
    assert_eq!(mock.requested_urls().len(), 1, "young index: no request");
    let later = TitledbCache::new(&mock, dir.path(), 1_000 + period).index_for("it")?;
    assert_eq!(later.fetched_at, 1_000 + period);
    assert_eq!(mock.requested_urls().len(), 2, "old index: asked again");
    Ok(())
}

/// A language without a file falls back to English; a failed refresh keeps the old index.
#[test]
fn missing_language_and_failed_refresh_fall_back() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mock = MockHttpClient::new();
    mock.register(&url_of("US.en.json"), &text("titledb", "US.en.json")?);
    let index = TitledbCache::new(&mock, dir.path(), 10).index_for("pt")?;
    assert_eq!(
        index.name_count(),
        5,
        "PT has no file here, English stands in"
    );
    let urls = mock.requested_urls();
    assert!(
        urls[0].ends_with("PT.pt.json") && urls[1].ends_with("US.en.json"),
        "{urls:?}"
    );
    let down = MockHttpClient::new();
    down.register_status(&url_of("US.en.json"), 503, "");
    let period = zl_config::switch::TITLEDB_REFRESH_SECS;
    let old = TitledbCache::new(&down, dir.path(), 10 + period).index_for("en")?;
    assert_eq!(old.fetched_at, 10, "the old index stands in");
    let empty = tempfile::tempdir()?;
    let failed = TitledbCache::new(&down, empty.path(), 10).index_for("en");
    assert!(matches!(failed, Err(MetaError::Network(_))));
    Ok(())
}

/// A client whose file download always fails, to check the code of the error.
struct Broken;

impl HttpClient for Broken {
    fn get(&self, _: &str, _: &[(&str, &str)]) -> Result<zl_net::HttpResponse, HttpError> {
        Err(HttpError::Network("down".into()))
    }

    fn get_bytes(&self, _: &str, _: &[(&str, &str)]) -> Result<Vec<u8>, HttpError> {
        Err(HttpError::Network("down".into()))
    }

    fn post_json(
        &self,
        _: &str,
        _: &str,
        _: &[(&str, &str)],
    ) -> Result<zl_net::HttpResponse, HttpError> {
        Err(HttpError::Network("down".into()))
    }
}

/// With no network and no index there is no catalogue, and the error says so.
#[test]
fn offline_without_an_index_is_an_error() -> TestResult {
    let dir = tempfile::tempdir()?;
    let got = TitledbCache::new(&Broken, dir.path(), 1).index_for("en");
    assert!(matches!(got, Err(MetaError::Network(_))));
    Ok(())
}

/// The answer of the search is read, and the entry for a game is picked as the table says.
#[test]
fn nintendo_picks_follow_the_table() -> TestResult {
    let mock = MockHttpClient::new();
    mock.register(
        "searching.nintendo-europe.com",
        &text("nintendo-eu", "answer.json")?,
    );
    let entries = NintendoEu::new(&mock).search("Hollow Knight")?;
    let table = json("nintendo-eu", "picks.json")?;
    let titles: Vec<&str> = entries.iter().map(|e| e.title.as_str()).collect();
    assert_eq!(
        titles,
        strings(&table["parsed"])
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
    );
    for case in table["picks"].as_array().ok_or("picks")? {
        let picked = pick_entry(&entries, case["titleId"].as_str(), &strings(&case["names"]));
        let title = picked.map(|e| e.title.as_str());
        assert_eq!(title, case["title"].as_str(), "{}", case["name"]);
        let square = picked
            .and_then(|e| e.square.as_deref())
            .and_then(|u| u.rsplit('/').next());
        assert_eq!(square, case["square"].as_str(), "{}", case["name"]);
    }
    let silksong = entries
        .iter()
        .find(|e| e.title.contains("Silksong"))
        .ok_or("silksong")?;
    let wide = silksong.wide.as_deref().and_then(|u| u.rsplit('/').next());
    assert_eq!(
        wide,
        table["wide"]["wide"].as_str(),
        "the 2:1 art stands in for the 16:9"
    );
    Ok(())
}

/// The search is a plain, escaped query and does not read a title as search syntax.
#[test]
fn the_search_url_is_plain() -> TestResult {
    let url = NintendoEu::search_url("Baldur's Gate: \"Dark\" +Alliance");
    assert!(url.contains("q=Baldurs%20Gate%20Dark%20Alliance&"), "{url}");
    assert!(url.contains("fq=type%3AGAME"), "{url}");
    let mock = MockHttpClient::new();
    assert!(NintendoEu::new(&mock).search("  !! ")?.is_empty());
    assert!(
        mock.requested_urls().is_empty(),
        "a blank term asks nothing"
    );
    mock.register_status("searching.nintendo-europe.com", 500, "");
    assert!(matches!(
        NintendoEu::new(&mock).search("Mario"),
        Err(MetaError::Network(_))
    ));
    Ok(())
}

/// Art is downloaded only from Nintendo's own media address.
#[test]
fn art_must_come_from_nintendo() {
    let mock = MockHttpClient::new();
    let eu = NintendoEu::new(&mock);
    assert!(matches!(
        eu.download("https://evil.example/a.jpg"),
        Err(MetaError::Parse(_))
    ));
    assert!(mock.requested_urls().is_empty());
}
