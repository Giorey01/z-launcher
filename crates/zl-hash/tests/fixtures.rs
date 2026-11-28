//! Runs `hash_file` on the shared fixtures and compares with the digests Python computed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use serde::Deserialize;
use zl_hash::{hash_file, Digests, EntryHash, HashError, Limits};

/// The expected file of the fixtures.
#[derive(Deserialize)]
struct Expected {
    /// One case per file.
    cases: Vec<Case>,
}

/// What `hash_file` must answer for one file.
#[derive(Deserialize)]
struct Case {
    /// File name in `fixtures/hash`.
    file: String,
    /// Container spelling, for a success.
    container: Option<String>,
    /// Entries, for a success.
    entries: Option<Vec<Item>>,
    /// Error code, for a failure.
    error: Option<String>,
}

/// One expected entry.
#[derive(Deserialize)]
struct Item {
    /// Entry name inside the archive.
    entry: String,
    /// Size in bytes.
    size: u64,
    /// Digests of the whole content.
    crc32: Option<String>,
    /// MD5.
    md5: Option<String>,
    /// SHA1.
    sha1: Option<String>,
    /// Digests without the header.
    headerless: Option<Headerless>,
}

/// The expected digests without the header.
#[derive(Deserialize)]
struct Headerless {
    /// Bytes of header.
    header_bytes: u32,
    /// CRC32.
    crc32: String,
    /// MD5.
    md5: String,
    /// SHA1.
    sha1: String,
}

/// Folder of the fixtures.
fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/hash")
}

/// The digests as the fixtures spell them.
fn digests(d: &Digests) -> (Option<&str>, Option<&str>, Option<&str>) {
    (d.crc32.as_deref(), d.md5.as_deref(), d.sha1.as_deref())
}

/// Checks one entry against the expectation.
fn check_entry(file: &str, got: &EntryHash, want: &Item) {
    assert_eq!(got.entry, want.entry, "{file}: entry name");
    assert_eq!(got.size, want.size, "{file} {}: size", want.entry);
    let full = (
        want.crc32.as_deref(),
        want.md5.as_deref(),
        want.sha1.as_deref(),
    );
    assert_eq!(digests(&got.full), full, "{file} {}: digests", want.entry);
    match (&got.headerless, &want.headerless) {
        (None, None) => {}
        (Some(g), Some(w)) => {
            assert_eq!(g.header_bytes, w.header_bytes, "{file}: header bytes");
            let d = (Some(w.crc32.as_str()), Some(w.md5.as_str()));
            assert_eq!((g.digests.crc32.as_deref(), g.digests.md5.as_deref()), d);
            assert_eq!(g.digests.sha1.as_deref(), Some(w.sha1.as_str()));
        }
        _ => panic!("{file}: headerless presence differs"),
    }
}

/// Every fixture hashes to the digests written next to it, or fails with its code.
#[test]
fn fixtures_match_the_expected_digests() {
    let text = std::fs::read_to_string(dir().join("expected.json")).unwrap();
    let expected: Expected = serde_json::from_str(&text).unwrap();
    assert!(expected.cases.len() >= 10);
    for case in expected.cases {
        let result = hash_file(&dir().join(&case.file), &Limits::default(), &|| false);
        match (result, case.error, case.entries) {
            (Ok(mut done), None, Some(mut items)) => {
                // 7z lists its entries in an order of its own: compare by name.
                done.entries.sort_by(|a, b| a.entry.cmp(&b.entry));
                items.sort_by(|a, b| a.entry.cmp(&b.entry));
                assert_eq!(Some(done.container.as_str().to_string()), case.container);
                assert_eq!(done.entries.len(), items.len(), "{}: entries", case.file);
                for (got, want) in done.entries.iter().zip(&items) {
                    check_entry(&case.file, got, want);
                }
            }
            (Err(err), Some(code), _) => assert_eq!(err.code(), code, "{}", case.file),
            (other, _, _) => panic!("{}: unexpected {:?}", case.file, other.map(|_| ())),
        }
    }
}

/// A stop request ends the work with `Cancelled`, whatever the container.
#[test]
fn stop_request_cancels() {
    for name in ["plain.bin", "set.zip", "set.7z", "set.rar"] {
        let err = hash_file(&dir().join(name), &Limits::default(), &|| true).unwrap_err();
        assert!(matches!(err, HashError::Cancelled), "{name}: {err}");
    }
}

/// Limits turn a file or an entry that is too large into `too_large`, and cap the entry count.
#[test]
fn limits_are_enforced() {
    let small = Limits {
        max_file_bytes: 100,
        max_archive_bytes: 100,
        max_entry_bytes: 100,
        ..Limits::default()
    };
    for name in ["plain.bin", "set.zip", "set.7z", "set.rar"] {
        let err = hash_file(&dir().join(name), &small, &|| false).unwrap_err();
        assert_eq!(err.code(), "too_large", "{name}");
    }
    // Only the entry under the limit is hashed; the other one is counted as skipped.
    let one = Limits {
        max_entry_bytes: 100,
        ..Limits::default()
    };
    let zip = hash_file(&dir().join("set.zip"), &one, &|| false).unwrap();
    assert_eq!((zip.entries.len(), zip.skipped), (1, 1));
    assert_eq!(zip.entries[0].entry, "roms/a.nes");
    let cap = Limits {
        max_entries: 1,
        ..Limits::default()
    };
    let seven = hash_file(&dir().join("set.7z"), &cap, &|| false).unwrap();
    assert!(seven.truncated);
    assert_eq!(seven.entries.len(), 1);
    // The RAR holds two entries of at most 100 bytes (80 and 96); the other four are skipped.
    let rar = hash_file(&dir().join("set.rar"), &one, &|| false).unwrap();
    assert_eq!((rar.entries.len(), rar.skipped), (2, 4));
    let rar_cap = hash_file(&dir().join("set.rar"), &cap, &|| false).unwrap();
    assert!(rar_cap.truncated);
    assert_eq!(rar_cap.entries.len(), 1);
}

/// A file that does not exist is an I/O error, which a later run may retry.
#[test]
fn missing_file_is_transient() {
    let err = hash_file(&dir().join("nope.bin"), &Limits::default(), &|| false).unwrap_err();
    assert!(err.is_transient());
    assert_eq!(err.code(), "io");
}

/// The RAR sets made by the official RAR (RAR 4 volumes and solid, RAR 5 solid volumes) hash to
/// the files `rar.json` lists, each read through its first volume.
#[test]
fn real_rar_sets_list_the_files_unrar_found() {
    let base = dir().join("../archive");
    let text = std::fs::read_to_string(base.join("rar.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    for case in json["cases"].as_array().unwrap() {
        if !case["password"].is_null() {
            continue;
        }
        let name = case["name"].as_str().unwrap();
        let first = base.join(
            case["first"]
                .as_str()
                .unwrap()
                .trim_start_matches("archive/"),
        );
        let done = hash_file(&first, &Limits::default(), &|| false).unwrap();
        let mut got: Vec<String> = done.entries.iter().map(|e| e.entry.clone()).collect();
        let mut want: Vec<String> = case["files"].as_object().unwrap().keys().cloned().collect();
        got.sort();
        want.sort();
        assert_eq!(got, want, "{name}");
        assert_eq!(done.container.as_str(), "rar", "{name}");
    }
}

/// An encrypted set is `password`, a later volume does not start a set, and a RAR whose data
/// was changed after it was written fails its own checksum as `damaged`.
#[test]
fn rar_failures_have_their_codes() {
    let base = dir().join("../archive/rar");
    let limits = Limits::default();
    let locked = hash_file(&base.join("rar5-password/set.part1.rar"), &limits, &|| {
        false
    });
    assert_eq!(locked.unwrap_err().code(), "password");
    let later = hash_file(&base.join("rar5-volumes/set.part2.rar"), &limits, &|| false);
    assert_eq!(later.unwrap_err().code(), "unsupported");

    let tmp = tempfile::tempdir().unwrap();
    let mut bytes = std::fs::read(dir().join("set.rar")).unwrap();
    let at = bytes.windows(4).position(|w| w == b"NES\x1a").unwrap() + 20;
    bytes[at] ^= 0xff;
    let broken = tmp.path().join("broken.rar");
    std::fs::write(&broken, &bytes).unwrap();
    let err = hash_file(&broken, &limits, &|| false).unwrap_err();
    assert_eq!(err.code(), "damaged");
    assert!(!err.is_transient());

    let text = tmp.path().join("fake.rar");
    std::fs::write(&text, b"this is not a RAR archive at all").unwrap();
    assert_eq!(
        hash_file(&text, &limits, &|| false).unwrap_err().code(),
        "damaged"
    );
}

/// A stop request in the middle of a large RAR ends the work with `Cancelled` and does not leave
/// the decoding thread waiting.
#[test]
fn stop_in_the_middle_of_a_rar() {
    let first = dir().join("../archive/rar/rar5-single/set.rar");
    let asked = std::cell::Cell::new(0u32);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() > 3
    };
    let err = hash_file(&first, &Limits::default(), &stop).unwrap_err();
    assert!(matches!(err, HashError::Cancelled), "{err}");
    assert!(asked.get() > 3);
}
