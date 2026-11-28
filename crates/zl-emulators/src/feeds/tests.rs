//! The readers of the three kinds of source, against the answers saved in
//! `fixtures/emulators` (live answers trimmed to what the reader uses) and a mock client.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::json;
use zl_net::MockHttpClient;
use zl_platforms::ReleaseSource;

use super::*;

/// A live GitHub answer: Azahar 2127.0.1, with its two Android flavors.
const AZAHAR: &str = include_str!("../../../../fixtures/emulators/github-azahar-latest.json");
/// A live Forgejo answer: Eden, with its Android flavors.
const EDEN: &str = include_str!("../../../../fixtures/emulators/forgejo-eden-latest.json");
/// The versions folder page of RetroArch's build server.
const RETROARCH: &str = include_str!("../../../../fixtures/emulators/retroarch-stable-index.html");

/// The Azahar source of the database.
fn azahar_source() -> ReleaseSource {
    serde_json::from_value(json!({
        "package": "org.azahar_emu.azahar", "kind": "github", "repo": "azahar-emu/azahar",
        "asset": "^azahar-android-vanilla-.*\\.apk$"
    }))
    .unwrap()
}

/// The RetroArch source of the database.
fn retroarch_source() -> ReleaseSource {
    serde_json::from_value(json!({
        "package": "com.retroarch.aarch64", "kind": "index",
        "index_url": "https://buildbot.libretro.com/stable/",
        "list_pattern": "/stable/(\\d+\\.\\d+\\.\\d+)/",
        "download_url": "https://buildbot.libretro.com/stable/{version}/android/RetroArch_aarch64.apk"
    }))
    .unwrap()
}

#[test]
fn a_github_release_gives_the_matching_apk_with_its_checksum() {
    let latest = forge::latest(
        AZAHAR,
        "^azahar-android-vanilla-.*\\.apk$",
        false,
        r"\d+(?:\.\d+)*",
    )
    .unwrap();
    assert_eq!(latest.tag, "2127.0.1");
    assert_eq!(latest.version, "2127.0.1");
    assert_eq!(latest.asset_name, "azahar-android-vanilla-2127.0.1.apk");
    assert!(latest
        .download_url
        .ends_with("/azahar-android-vanilla-2127.0.1.apk"));
    assert_eq!(latest.published.as_deref(), Some("2026-11-24"));
    assert_eq!(latest.sha256.as_deref().map(str::len), Some(64));
    assert!(latest.size.is_some_and(|s| s > 1_000_000));
}

#[test]
fn the_asset_pattern_picks_the_flavor() {
    let play = forge::latest(AZAHAR, "googleplay", false, r"\d+(?:\.\d+)*").unwrap();
    assert!(play.asset_name.contains("googleplay"));
    let none = forge::latest(AZAHAR, "\\.zip$", false, r"\d+(?:\.\d+)*");
    assert_eq!(none, Err(Problem::NoAsset));
}

#[test]
fn the_notes_are_cut_to_an_excerpt() {
    let latest = forge::latest(AZAHAR, "vanilla", false, r"\d+(?:\.\d+)*").unwrap();
    let notes = latest.changelog.unwrap();
    assert!(notes.starts_with("This update is an amendment"));
    assert!(notes.ends_with("..."));
    assert!(notes.chars().count() <= zl_config::emulators::CHANGELOG_EXCERPT_CHARS + 3);
    assert!(!notes.contains('\r'));
}

#[test]
fn a_forgejo_release_has_no_checksum_and_no_size() {
    let latest = forge::latest(
        EDEN,
        "^Eden-Android-.*-standard\\.apk$",
        false,
        r"\d+(?:\.\d+)*",
    )
    .unwrap();
    assert_eq!(latest.version, "0.2.1");
    assert_eq!(latest.asset_name, "Eden-Android-v0.2.1-standard.apk");
    assert_eq!(latest.sha256, None);
    assert_eq!(latest.size, None);
}

#[test]
fn with_prereleases_the_list_is_read_and_drafts_are_skipped() {
    let release: serde_json::Value = serde_json::from_str(AZAHAR).unwrap();
    let mut draft = release.clone();
    draft["draft"] = json!(true);
    draft["tag_name"] = json!("9999.0");
    let list = serde_json::to_string(&json!([draft, release])).unwrap();
    let latest = forge::latest(&list, "vanilla", true, r"\d+(?:\.\d+)*").unwrap();
    assert_eq!(latest.tag, "2127.0.1");
}

#[test]
fn a_tag_without_numbers_keeps_the_tag_as_its_version() {
    let release: serde_json::Value = serde_json::from_str(AZAHAR).unwrap();
    let mut named = release;
    named["tag_name"] = json!("nightly");
    let text = serde_json::to_string(&named).unwrap();
    let latest = forge::latest(&text, "vanilla", false, r"\d+(?:\.\d+)*").unwrap();
    assert_eq!(latest.version, "nightly");
}

#[test]
fn an_answer_that_is_not_a_release_is_a_bad_response() {
    let latest = forge::latest("<html>", "x", false, r"\d+");
    assert_eq!(latest, Err(Problem::BadResponse));
    let empty = forge::latest("[]", "x", true, r"\d+");
    assert_eq!(empty, Err(Problem::BadResponse));
}

#[test]
fn a_pattern_that_does_not_compile_is_a_bad_source() {
    assert_eq!(
        forge::latest(AZAHAR, "(", false, r"\d+"),
        Err(Problem::BadSource)
    );
    assert_eq!(
        forge::latest(AZAHAR, "x", false, "("),
        Err(Problem::BadSource)
    );
    assert_eq!(index::latest("x", "(", "u"), Err(Problem::BadSource));
}

#[test]
fn the_index_gives_the_highest_version_not_the_last_in_the_page() {
    let latest = index::latest(
        RETROARCH,
        "/stable/(\\d+\\.\\d+\\.\\d+)/",
        "https://buildbot.libretro.com/stable/{version}/android/RetroArch_aarch64.apk",
    )
    .unwrap();
    assert_eq!(latest.version, "1.22.2");
    assert_eq!(latest.asset_name, "RetroArch_aarch64.apk");
    assert_eq!(
        latest.download_url,
        "https://buildbot.libretro.com/stable/1.22.2/android/RetroArch_aarch64.apk"
    );
    assert_eq!(latest.sha256, None);
}

#[test]
fn an_index_page_without_versions_is_a_bad_response() {
    assert_eq!(
        index::latest("<p>maintenance</p>", "/stable/(\\d+)/", "u/{version}"),
        Err(Problem::BadResponse)
    );
}

#[test]
fn the_address_asked_follows_the_kind_and_the_prerelease_choice() {
    assert_eq!(
        request_url(&azahar_source()),
        "https://api.github.com/repos/azahar-emu/azahar/releases/latest"
    );
    let eden: ReleaseSource = serde_json::from_value(json!({
        "package": "p", "kind": "forgejo", "host": "git.eden-emu.dev",
        "repo": "eden-emu/eden", "asset": "x", "prereleases": true
    }))
    .unwrap();
    assert_eq!(
        request_url(&eden),
        "https://git.eden-emu.dev/api/v1/repos/eden-emu/eden/releases?per_page=1&limit=1"
    );
    assert_eq!(
        request_url(&retroarch_source()),
        "https://buildbot.libretro.com/stable/"
    );
}

#[test]
fn a_conditional_request_costs_nothing_when_nothing_changed() {
    let client = MockHttpClient::new();
    let url = request_url(&azahar_source());
    client.register_with_headers(&url, 200, AZAHAR, &[("ETag", "W/\"abc\"")]);
    let first = fetch(&client, &azahar_source(), None).unwrap();
    let Fetched::Fresh { etag, .. } = first else {
        panic!("a first request has an answer");
    };
    assert_eq!(etag.as_deref(), Some("W/\"abc\""));

    client.register_with_headers(&url, 304, "", &[]);
    let second = fetch(&client, &azahar_source(), etag.as_deref()).unwrap();
    assert_eq!(second, Fetched::NotModified);
    let sent = client.requests();
    assert_eq!(sent[0].header("If-None-Match"), None);
    assert_eq!(sent[1].header("If-None-Match"), Some("W/\"abc\""));
    assert_eq!(sent[1].header("User-Agent"), Some("Z-Launcher"));
}

#[test]
fn what_goes_wrong_is_a_code() {
    let source = azahar_source();
    let url = request_url(&source);
    let client = MockHttpClient::new();
    let problem = |status: u16, headers: &[(&str, &str)]| {
        client.register_with_headers(&url, status, "{}", headers);
        fetch(&client, &source, None).unwrap_err()
    };
    assert_eq!(problem(404, &[]), Problem::NotFound);
    assert_eq!(problem(429, &[]), Problem::RateLimited);
    assert_eq!(
        problem(403, &[("X-RateLimit-Remaining", "0")]),
        Problem::RateLimited
    );
    assert_eq!(problem(403, &[]), Problem::BadResponse);
    assert_eq!(problem(500, &[]), Problem::BadResponse);
    let silent = MockHttpClient::new();
    assert_eq!(
        fetch(&silent, &source, None).unwrap_err(),
        Problem::NotFound
    );
}
