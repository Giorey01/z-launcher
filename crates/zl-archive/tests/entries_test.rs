//! Looking inside archives without extracting them: the list of files, one file read into memory
//! and the streaming of a RAR set into writers, on the RAR cases of `fixtures/archive/rar.json`
//! (expected contents from the official UnRAR) and on a zip and a 7z written by the tests.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tempfile::tempdir;
use zl_archive::{list, rar, read_entry, ArchiveError, ArchiveExtractor, ArchiveFailure};

/// The repository's `fixtures` folder.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

/// The cases of `rar.json`.
fn cases() -> Vec<Value> {
    let text = std::fs::read_to_string(fixtures().join("archive/rar.json")).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    doc["cases"].as_array().unwrap().clone()
}

/// The first volume of a case.
fn first_of(case: &Value) -> PathBuf {
    fixtures().join(case["first"].as_str().unwrap())
}

/// The sha256 of `bytes`, in hex.
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The list of every case without a password names the files UnRAR extracted, with the sizes
/// the extraction really produces (which differ from zero for every file but the empty ones).
#[test]
fn rar_list_matches_the_extraction() {
    for case in cases().iter().filter(|c| c["password"].is_null()) {
        let first = first_of(case);
        let name = case["name"].as_str().unwrap();
        let mut listed = list(&first, None).unwrap();
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        let out = tempdir().unwrap();
        ArchiveExtractor::extract(&first, out.path(), None).unwrap();
        let wanted = case["files"].as_object().unwrap();
        assert_eq!(listed.len(), wanted.len(), "{name}");
        for item in &listed {
            assert!(wanted.contains_key(&item.name), "{name}: {}", item.name);
            let size = std::fs::metadata(out.path().join(&item.name))
                .unwrap()
                .len();
            assert_eq!(item.size, size, "{name}: {}", item.name);
        }
    }
}

/// One file read from a RAR (single, solid set in volumes) has the sha256 UnRAR printed.
#[test]
fn rar_read_entry_gives_the_file() {
    for name in ["rar5-single", "rar5-solid-volumes", "rar4-solid"] {
        let case = cases().into_iter().find(|c| c["name"] == name).unwrap();
        for (file, want) in case["files"].as_object().unwrap() {
            let bytes = read_entry(&first_of(&case), file, None, u64::MAX).unwrap();
            assert_eq!(sha256(&bytes), want.as_str().unwrap(), "{name}: {file}");
        }
    }
}

/// The byte limit caps what is kept, and a name that is not in the archive is `NotFound`.
#[test]
fn read_entry_limit_and_missing_name() {
    let case = cases()
        .into_iter()
        .find(|c| c["name"] == "rar5-single")
        .unwrap();
    let first = first_of(&case);
    let head = read_entry(&first, "game/data/disc.bin", None, 10).unwrap();
    assert_eq!(head.len(), 10);
    let whole = read_entry(&first, "game/data/disc.bin", None, u64::MAX).unwrap();
    assert_eq!(&whole[..10], &head[..]);
    let err = read_entry(&first, "game/nothing.bin", None, 10).unwrap_err();
    assert!(matches!(err, ArchiveError::NotFound(_)), "{err}");
    let err = read_entry(&fixtures().join("nope.rar"), "a", None, 10).unwrap_err();
    assert!(matches!(err, ArchiveError::NotFound(_)), "{err}");
    let err = list(&fixtures().join("archive.json"), None).unwrap_err();
    assert!(matches!(
        err,
        ArchiveError::NotFound(_) | ArchiveError::UnsupportedFormat(_)
    ));
}

/// An encrypted set cannot be listed without its password, and with it the list is the same.
#[test]
fn rar_password_is_needed_to_list() {
    let case = cases()
        .into_iter()
        .find(|c| c["name"] == "rar5-headers")
        .unwrap();
    let first = first_of(&case);
    let err = list(&first, None).unwrap_err();
    assert_eq!(err.failure(), ArchiveFailure::Password);
    let err = list(&first, Some("wrong")).unwrap_err();
    assert_eq!(err.failure(), ArchiveFailure::Password);
    let names: Vec<String> = list(&first, Some("Secret123"))
        .unwrap()
        .into_iter()
        .map(|e| e.name)
        .collect();
    assert_eq!(names.len(), case["files"].as_object().unwrap().len());
}

/// Streaming hands every file of a solid, split set to the writer given for it, in order, with
/// the size the header declared; a writer that fails ends the run with an error.
#[test]
fn rar_stream_feeds_the_writers() {
    let case = cases()
        .into_iter()
        .find(|c| c["name"] == "rar5-solid-volumes")
        .unwrap();
    let first = first_of(&case);
    let seen: Arc<Mutex<Vec<(String, u64, usize)>>> = Arc::default();
    let log = seen.clone();
    rar::stream(&first, None, |member| {
        let slot = {
            let mut rows = log.lock().unwrap();
            rows.push((member.name.clone(), member.size, 0));
            rows.len() - 1
        };
        Ok(Some(Box::new(Counter {
            rows: log.clone(),
            slot,
        })))
    })
    .unwrap();
    let rows = seen.lock().unwrap();
    assert_eq!(rows.len(), case["files"].as_object().unwrap().len());
    for (name, declared, written) in rows.iter() {
        assert_eq!(*declared, *written as u64, "{name}");
    }
    let broken = rar::stream(&first, None, |_| Err(std::io::Error::other("refused")));
    assert!(broken.is_err());
}

/// Counts the bytes written for one row of the log.
struct Counter {
    /// The log of the run.
    rows: Arc<Mutex<Vec<(String, u64, usize)>>>,
    /// The row of this file.
    slot: usize,
}

impl Write for Counter {
    /// Adds the bytes to the row.
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.rows.lock().unwrap()[self.slot].2 += buf.len();
        Ok(buf.len())
    }

    /// Nothing is buffered.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A zip and a 7z written here are listed without their folders and give their files back.
#[test]
fn zip_and_7z_are_listed_and_read() {
    let dir = tempdir().unwrap();
    let zip_path = dir.path().join("set.zip");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    zip.add_directory("roms/", options).unwrap();
    zip.start_file("roms/a.bin", options).unwrap();
    zip.write_all(b"alpha").unwrap();
    zip.start_file("b.bin", options).unwrap();
    zip.write_all(b"bravo!").unwrap();
    zip.finish().unwrap();

    let src = dir.path().join("src");
    std::fs::create_dir_all(src.join("roms")).unwrap();
    std::fs::write(src.join("roms/a.bin"), b"alpha").unwrap();
    std::fs::write(src.join("b.bin"), b"bravo!").unwrap();
    let seven_path = dir.path().join("set.7z");
    sevenz_rust2::compress_to_path(&src, &seven_path).unwrap();

    for path in [zip_path, seven_path] {
        let mut files = list(&path, None).unwrap();
        files.sort_by(|a, b| a.name.cmp(&b.name));
        let shown: Vec<(&str, u64)> = files.iter().map(|f| (f.name.as_str(), f.size)).collect();
        assert_eq!(shown, [("b.bin", 6), ("roms/a.bin", 5)], "{path:?}");
        assert_eq!(
            read_entry(&path, "roms/a.bin", None, 100).unwrap(),
            b"alpha"
        );
        assert_eq!(read_entry(&path, "b.bin", None, 3).unwrap(), b"bra");
        let err = read_entry(&path, "c.bin", None, 3).unwrap_err();
        assert!(matches!(err, ArchiveError::NotFound(_)), "{path:?}: {err}");
    }
    let other = dir.path().join("set.tar");
    std::fs::write(&other, b"x").unwrap();
    assert!(matches!(
        list(&other, None).unwrap_err(),
        ArchiveError::UnsupportedFormat(_)
    ));
}
