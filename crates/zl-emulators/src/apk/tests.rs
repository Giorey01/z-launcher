//! The APK download: naming, checksum, cleanup and what a failed transfer leaves behind.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;

use super::*;

/// The release of an emulator whose APK holds `body`, with its real checksum when `checked`.
fn release(version: &str, body: &[u8], checked: bool) -> LatestRelease {
    let digest = ring::digest::digest(&SHA256, body);
    let hex: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    LatestRelease {
        tag: format!("v{version}"),
        version: version.to_string(),
        published: None,
        changelog: None,
        asset_name: "a.apk".to_string(),
        download_url: "https://example.org/a.apk".to_string(),
        size: None,
        sha256: checked.then_some(hex),
    }
}

/// A transfer that writes `body` where it is asked to.
fn writes(body: &[u8]) -> impl FnOnce(&str, &Path) -> Result<u64, HttpError> + '_ {
    move |_, path| {
        std::fs::write(path, body).map_err(|e| HttpError::Io(e.to_string()))?;
        Ok(body.len() as u64)
    }
}

#[test]
fn the_apk_lands_named_after_the_package_and_the_version() {
    let dir = tempfile::tempdir().unwrap();
    let body = b"apk bytes";
    let path = fetch_apk(
        dir.path(),
        "org.x.app",
        &release("1.2", body, true),
        writes(body),
    )
    .unwrap();
    assert_eq!(path, dir.path().join("org.x.app-1.2.apk"));
    assert_eq!(std::fs::read(&path).unwrap(), body);
}

#[test]
fn a_file_that_is_not_the_published_one_is_refused_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    let wrong = release("1.2", b"the real apk", true);
    let err = fetch_apk(dir.path(), "org.x.app", &wrong, writes(b"a tampered apk")).unwrap_err();
    assert!(matches!(err, ApkError::ChecksumMismatch));
    assert!(!dir.path().join("org.x.app-1.2.apk").exists());
}

#[test]
fn without_a_checksum_the_file_is_taken_as_it_comes() {
    let dir = tempfile::tempdir().unwrap();
    let path = fetch_apk(
        dir.path(),
        "p",
        &release("3", b"x", false),
        writes(b"anything"),
    )
    .unwrap();
    assert!(path.exists());
}

#[test]
fn a_verified_file_that_is_already_there_is_not_downloaded_again() {
    let dir = tempfile::tempdir().unwrap();
    let body = b"apk bytes";
    let latest = release("1.2", body, true);
    fetch_apk(dir.path(), "p", &latest, writes(body)).unwrap();
    let calls = Cell::new(0);
    let again = fetch_apk(dir.path(), "p", &latest, |_, _| {
        calls.set(calls.get() + 1);
        Ok(0)
    });
    assert!(again.is_ok());
    assert_eq!(calls.get(), 0);
}

#[test]
fn a_corrupt_leftover_is_downloaded_again() {
    let dir = tempfile::tempdir().unwrap();
    let body = b"apk bytes";
    std::fs::write(dir.path().join("p-1.2.apk"), b"half").unwrap();
    let path = fetch_apk(dir.path(), "p", &release("1.2", body, true), writes(body)).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), body);
}

#[test]
fn older_apks_of_the_package_go_and_those_of_other_packages_stay() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["p-1.0.apk", "p-1.1.apk.part", "q-1.0.apk"] {
        std::fs::write(dir.path().join(name), b"old").unwrap();
    }
    fetch_apk(dir.path(), "p", &release("2.0", b"n", false), writes(b"n")).unwrap();
    let mut left: Vec<String> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["p-2.0.apk", "q-1.0.apk"]);
}

#[test]
fn a_failed_transfer_is_reported_and_keeps_the_older_apk() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("p-1.0.apk"), b"old").unwrap();
    let err = fetch_apk(dir.path(), "p", &release("2.0", b"n", false), |_, _| {
        Err(HttpError::Status(503))
    })
    .unwrap_err();
    assert!(matches!(err, ApkError::Transfer(HttpError::Status(503))));
    assert!(dir.path().join("p-1.0.apk").exists());
}

#[test]
fn a_hostile_version_cannot_leave_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let latest = release("../../etc/x", b"n", false);
    let path = fetch_apk(dir.path(), "p", &latest, writes(b"n")).unwrap();
    assert_eq!(path.parent().unwrap(), dir.path());
}
