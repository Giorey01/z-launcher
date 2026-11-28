//! A whole check against the shipped emulator database and a mock network that answers from the
//! live answers saved in `fixtures/emulators`.

use std::error::Error;

use zl_emulators::{check, Cache, EmulatorUpdate, InstalledPackage, Mode, Problem, UpdateState};
use zl_net::MockHttpClient;
use zl_platforms::{PlatformDb, SourceKind};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Azahar 2127.0.1, as GitHub answers.
const AZAHAR: &str = include_str!("../../../fixtures/emulators/github-azahar-latest.json");
/// Eden 0.2.1, as its forge answers.
const EDEN: &str = include_str!("../../../fixtures/emulators/forgejo-eden-latest.json");
/// The versions page of RetroArch's build server.
const RETROARCH: &str = include_str!("../../../fixtures/emulators/retroarch-stable-index.html");

/// Address of the Azahar release.
const AZAHAR_URL: &str = "https://api.github.com/repos/azahar-emu/azahar/releases/latest";
/// Address of the Eden release.
const EDEN_URL: &str = "https://git.eden-emu.dev/api/v1/repos/eden-emu/eden/releases/latest";
/// Address of the RetroArch versions page.
const RETROARCH_URL: &str = "https://buildbot.libretro.com/stable/";

/// A mock network that knows the three sources the fixtures cover.
fn network() -> MockHttpClient {
    let client = MockHttpClient::new();
    client.register_with_headers(AZAHAR_URL, 200, AZAHAR, &[("ETag", "W/\"az1\"")]);
    client.register_with_headers(EDEN_URL, 200, EDEN, &[]);
    client.register_with_headers(RETROARCH_URL, 200, RETROARCH, &[]);
    client
}

/// An installed app.
fn app(package: &str, version: &str) -> InstalledPackage {
    InstalledPackage {
        package: package.to_string(),
        version_name: Some(version.to_string()),
        version_code: 1,
    }
}

/// The entry of emulator `id`.
fn of<'a>(list: &'a [EmulatorUpdate], id: &str) -> Result<&'a EmulatorUpdate, Box<dyn Error>> {
    list.iter()
        .find(|u| u.emulator_id == id)
        .ok_or_else(|| format!("no {id}").into())
}

/// How many requests went to `url`.
fn asked(client: &MockHttpClient, url: &str) -> usize {
    client.requested_urls().iter().filter(|u| *u == url).count()
}

#[test]
fn each_emulator_is_compared_with_its_latest_release() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = [
        app("org.azahar_emu.azahar", "2126.0"),
        app("dev.eden.eden_emulator", "v0.2.1"),
        app("com.retroarch.aarch64", "1.22.2"),
    ];
    let list = check(
        &network(),
        &db,
        &installed,
        &mut Cache::default(),
        1000,
        Mode::Force,
    );
    let azahar = of(&list, "azahar")?;
    assert_eq!(azahar.state, UpdateState::UpdateAvailable);
    assert_eq!(azahar.installed_version.as_deref(), Some("2126.0"));
    assert_eq!(
        azahar.latest.as_ref().map(|l| l.version.as_str()),
        Some("2127.0.1")
    );
    assert_eq!(of(&list, "eden")?.state, UpdateState::UpToDate);
    assert_eq!(of(&list, "retroarch")?.state, UpdateState::UpToDate);
    Ok(())
}

#[test]
fn an_emulator_that_is_not_installed_can_be_installed() -> Res {
    let db = PlatformDb::embedded()?;
    let list = check(
        &network(),
        &db,
        &[],
        &mut Cache::default(),
        1000,
        Mode::Force,
    );
    let azahar = of(&list, "azahar")?;
    assert_eq!(azahar.state, UpdateState::NotInstalled);
    assert_eq!(azahar.installed_version, None);
    assert!(azahar.latest.is_some());
    Ok(())
}

#[test]
fn a_version_that_cannot_be_read_is_unknown_not_an_update() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = [app("org.azahar_emu.azahar", "nightly")];
    let list = check(
        &network(),
        &db,
        &installed,
        &mut Cache::default(),
        1,
        Mode::Force,
    );
    let azahar = of(&list, "azahar")?;
    assert_eq!(azahar.state, UpdateState::Unknown);
    assert_eq!(azahar.problem, Some(Problem::VersionUnreadable));
    Ok(())
}

#[test]
fn updates_come_first_then_the_installed_then_the_rest() -> Res {
    let db = PlatformDb::embedded()?;
    let installed = [
        app("org.azahar_emu.azahar", "1.0"),
        app("com.retroarch.aarch64", "1.22.2"),
    ];
    let list = check(
        &network(),
        &db,
        &installed,
        &mut Cache::default(),
        1,
        Mode::Force,
    );
    let ids: Vec<&str> = list.iter().map(|u| u.emulator_id.as_str()).collect();
    assert_eq!(&ids[..2], ["azahar", "retroarch"]);
    assert!(list[2..].iter().all(|u| u.installed_version.is_none()));
    Ok(())
}

#[test]
fn reading_only_the_saved_answers_never_touches_the_network() -> Res {
    let db = PlatformDb::embedded()?;
    let client = network();
    let mut cache = Cache::default();
    let before = check(&client, &db, &[], &mut cache, 1, Mode::Cached);
    assert!(client.requested_urls().is_empty());
    let azahar = of(&before, "azahar")?;
    assert_eq!(azahar.state, UpdateState::Unknown);
    assert_eq!(azahar.problem, Some(Problem::NotChecked));
    assert!(azahar.latest.is_none());

    check(&client, &db, &[], &mut cache, 2, Mode::Force);
    let asked_before = client.requested_urls().len();
    let after = check(&client, &db, &[], &mut cache, 3, Mode::Cached);
    assert_eq!(client.requested_urls().len(), asked_before);
    assert!(of(&after, "azahar")?.latest.is_some());
    Ok(())
}

#[test]
fn the_automatic_check_waits_for_the_saved_answer_to_get_old() -> Res {
    let db = PlatformDb::embedded()?;
    let client = network();
    let mut cache = Cache::default();
    check(&client, &db, &[], &mut cache, 1000, Mode::Due);
    assert_eq!(asked(&client, AZAHAR_URL), 1);

    check(&client, &db, &[], &mut cache, 1000 + 60, Mode::Due);
    assert_eq!(
        asked(&client, AZAHAR_URL),
        1,
        "fresh answers are not asked again"
    );

    let later = 1000 + zl_config::emulators::CACHE_TTL_SECS;
    client.register_with_headers(AZAHAR_URL, 304, "", &[]);
    let list = check(&client, &db, &[], &mut cache, later, Mode::Due);
    assert_eq!(asked(&client, AZAHAR_URL), 2);
    let sent = client.requests();
    let last = sent
        .iter()
        .rev()
        .find(|r| r.url == AZAHAR_URL)
        .ok_or("no request")?;
    assert_eq!(last.header("If-None-Match"), Some("W/\"az1\""));
    assert!(
        of(&list, "azahar")?.latest.is_some(),
        "a 304 keeps the saved release"
    );
    Ok(())
}

#[test]
fn a_source_that_fails_keeps_its_saved_release_and_says_why() -> Res {
    let db = PlatformDb::embedded()?;
    let client = network();
    let installed = [app("org.azahar_emu.azahar", "2126.0")];
    let mut cache = Cache::default();
    check(&client, &db, &installed, &mut cache, 1, Mode::Force);
    client.register_with_headers(AZAHAR_URL, 500, "", &[]);
    let list = check(&client, &db, &installed, &mut cache, 2, Mode::Force);
    let azahar = of(&list, "azahar")?;
    assert_eq!(azahar.state, UpdateState::UpdateAvailable);
    assert_eq!(azahar.problem, Some(Problem::BadResponse));
    Ok(())
}

#[test]
fn a_host_that_refuses_is_asked_no_more_in_the_same_run() -> Res {
    let db = PlatformDb::embedded()?;
    let client = MockHttpClient::new();
    client.register_with_headers(
        "https://api.github.com/",
        403,
        "{}",
        &[("X-RateLimit-Remaining", "0")],
    );
    let list = check(&client, &db, &[], &mut Cache::default(), 1, Mode::Force);
    let github_requests = client
        .requested_urls()
        .iter()
        .filter(|u| u.starts_with("https://api.github.com/"))
        .count();
    assert_eq!(github_requests, 1);
    let azahar = of(&list, "azahar")?;
    assert_eq!(azahar.state, UpdateState::SourceError);
    assert_eq!(azahar.problem, Some(Problem::RateLimited));
    assert_eq!(of(&list, "flycast")?.problem, Some(Problem::RateLimited));
    Ok(())
}

#[test]
fn the_check_counts_as_done_only_when_a_source_answered() -> Res {
    let db = PlatformDb::embedded()?;
    let offline = MockHttpClient::new();
    let mut cache = Cache::default();
    check(&offline, &db, &[], &mut cache, 5000, Mode::Force);
    assert!(
        cache.is_due(5001, 10),
        "nothing answered, so it is still due"
    );
    check(&network(), &db, &[], &mut cache, 5000, Mode::Force);
    assert!(!cache.is_due(5001, 10));
    Ok(())
}

#[test]
fn every_shipped_pattern_compiles() -> Res {
    let db = PlatformDb::embedded()?;
    let mut sources = 0;
    for emulator in db.emulators() {
        let Some(source) = &emulator.release else {
            continue;
        };
        sources += 1;
        regex::Regex::new(source.version_pattern())?;
        match &source.kind {
            SourceKind::Github { asset, .. } | SourceKind::Forgejo { asset, .. } => {
                regex::Regex::new(asset)?;
            }
            SourceKind::Index { list_pattern, .. } => {
                regex::Regex::new(list_pattern)?;
            }
        }
        assert!(source.verified, "{} is not verified", emulator.id);
    }
    assert!(sources >= 10);
    Ok(())
}
