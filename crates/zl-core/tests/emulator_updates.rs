//! The emulator manager through the service (RF-12): the list, the daily-check setting and the
//! APK download, over a mock network that answers from the live answers in `fixtures/emulators`.

use std::error::Error;

use serde_json::Value;
use zl_core::{
    ApkError, ApkFailure, InstalledPackage, Service, UpdateMode, UpdateProblem, UpdateState,
};
use zl_net::{HttpError, MockHttpClient};

/// Result type of the tests.
type Res = Result<(), Box<dyn Error>>;

/// Azahar 2127.0.1, as GitHub answers.
const AZAHAR: &str = include_str!("../../../fixtures/emulators/github-azahar-latest.json");
/// Address of the Azahar release.
const AZAHAR_URL: &str = "https://api.github.com/repos/azahar-emu/azahar/releases/latest";

/// The Azahar release with the checksum of `apk` as the digest of the vanilla asset.
fn azahar_for(apk: &[u8]) -> Result<String, Box<dyn Error>> {
    let digest = ring::digest::digest(&ring::digest::SHA256, apk);
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let mut release: Value = serde_json::from_str(AZAHAR)?;
    for asset in release["assets"].as_array_mut().ok_or("no assets")? {
        asset["digest"] = Value::String(format!("sha256:{hex}"));
    }
    Ok(serde_json::to_string(&release)?)
}

/// The mock network with Azahar's release answering `body`.
fn network(body: &str) -> MockHttpClient {
    let client = MockHttpClient::new();
    client.register_with_headers(AZAHAR_URL, 200, body, &[]);
    client
}

#[test]
fn the_list_compares_the_installed_app_and_remembers_the_answer() -> Res {
    let dir = tempfile::tempdir()?;
    let service = Service::open(dir.path())?;
    let installed = [InstalledPackage {
        package: "org.azahar_emu.azahar".to_string(),
        version_name: Some("2126.0".to_string()),
        version_code: 7,
    }];
    let client = network(AZAHAR);
    let list = service.emulator_updates(&client, &installed, UpdateMode::Force, 1000);
    let azahar = list
        .iter()
        .find(|u| u.emulator_id == "azahar")
        .ok_or("no azahar")?;
    assert_eq!(azahar.state, UpdateState::UpdateAvailable);

    let offline = MockHttpClient::new();
    let again = service.emulator_updates(&offline, &installed, UpdateMode::Cached, 2000);
    assert!(offline.requested_urls().is_empty());
    let saved = again
        .iter()
        .find(|u| u.emulator_id == "azahar")
        .ok_or("no azahar")?;
    assert_eq!(saved.state, UpdateState::UpdateAvailable);
    Ok(())
}

#[test]
fn the_daily_check_is_off_until_turned_on_and_then_waits_a_day() -> Res {
    let dir = tempfile::tempdir()?;
    let service = Service::open(dir.path())?;
    assert!(!service.emulator_auto_check()?);
    assert!(!service.emulator_updates_due(10)?);

    service.set_emulator_auto_check(true)?;
    assert!(service.emulator_auto_check()?);
    assert!(service.emulator_updates_due(10)?, "never checked");

    service.emulator_updates(&network(AZAHAR), &[], UpdateMode::Force, 10);
    assert!(!service.emulator_updates_due(10 + 3600)?);
    assert!(service.emulator_updates_due(10 + 24 * 3600)?);

    service.set_emulator_auto_check(false)?;
    assert!(!service.emulator_updates_due(10 + 48 * 3600)?);
    Ok(())
}

#[test]
fn the_download_is_checked_against_the_published_checksum() -> Res {
    let dir = tempfile::tempdir()?;
    let cache = tempfile::tempdir()?;
    let service = Service::open(dir.path())?;
    let apk = b"the apk";
    let client = network(&azahar_for(apk)?);
    let path = service
        .download_emulator_apk(&client, "azahar", cache.path(), 1, |url, dest| {
            assert!(url.ends_with("azahar-android-vanilla-2127.0.1.apk"));
            std::fs::write(dest, apk).map_err(|e| HttpError::Io(e.to_string()))?;
            Ok(apk.len() as u64)
        })
        .map_err(|e| format!("{e:?}"))?;
    assert_eq!(std::fs::read(&path)?, apk);
    assert!(path.starts_with(cache.path()));
    Ok(())
}

#[test]
fn a_download_that_does_not_match_the_checksum_is_refused() -> Res {
    let dir = tempfile::tempdir()?;
    let cache = tempfile::tempdir()?;
    let service = Service::open(dir.path())?;
    let client = network(&azahar_for(b"the real apk")?);
    let failed = service.download_emulator_apk(&client, "azahar", cache.path(), 1, |_, dest| {
        std::fs::write(dest, b"swapped").map_err(|e| HttpError::Io(e.to_string()))?;
        Ok(7)
    });
    assert!(matches!(
        failed,
        Err(ApkFailure::Apk(ApkError::ChecksumMismatch))
    ));
    Ok(())
}

#[test]
fn an_emulator_without_a_source_or_a_release_cannot_be_downloaded() -> Res {
    let dir = tempfile::tempdir()?;
    let cache = tempfile::tempdir()?;
    let service = Service::open(dir.path())?;
    let never =
        |_: &str, _: &std::path::Path| -> Result<u64, HttpError> { Err(HttpError::Cancelled) };
    let none =
        service.download_emulator_apk(&MockHttpClient::new(), "ppsspp", cache.path(), 1, never);
    assert!(matches!(none, Err(ApkFailure::UnknownEmulator)));
    let missing =
        service.download_emulator_apk(&MockHttpClient::new(), "azahar", cache.path(), 1, never);
    assert!(matches!(
        missing,
        Err(ApkFailure::NoRelease(UpdateProblem::NotFound))
    ));
    Ok(())
}
