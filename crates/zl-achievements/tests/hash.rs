//! The RetroAchievements hash through rcheevos: the cases of `fixtures/achievements/hashes.json`
//! (ROMs made from a recipe, expected hashes worked out apart with Python's hashlib), from a
//! buffer, from a file and from inside a zip, a 7z and a RAR; and a disc (cue sheet and image of
//! `fixtures/achievements/disc`) hashed from files and from the three kinds of archive.

#![allow(clippy::unwrap_used)]
mod support;

use std::path::PathBuf;

use serde_json::Value;
use zl_achievements::{
    console_of, hash_archive, hash_buffer, hash_file, hash_rom, hash_rom_in, HashFailure,
};

/// The cases of the fixture.
fn cases() -> Vec<Value> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/achievements/hashes.json");
    let json: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    json["cases"].as_array().unwrap().clone()
}

/// The bytes of the ROM of a case, as the recipe in the fixture says.
fn rom_of(case: &Value) -> Vec<u8> {
    let prefix_hex = case["prefix_hex"].as_str().unwrap();
    let mut rom: Vec<u8> = (0..prefix_hex.len() / 2)
        .map(|i| u8::from_str_radix(&prefix_hex[i * 2..i * 2 + 2], 16).unwrap())
        .collect();
    let seed = case["seed"].as_u64().unwrap();
    for i in 0..case["body_size"].as_u64().unwrap() {
        rom.push(((i * 131 + (i >> 8) * 17 + seed) & 0xFF) as u8);
    }
    if case["transform"] == "v64" {
        for pair in rom.chunks_mut(2) {
            pair.swap(0, 1);
        }
    }
    rom
}

#[test]
fn every_case_hashes_to_the_expected_digest_from_a_buffer() {
    for case in cases() {
        let console = case["console"].as_u64().unwrap() as u32;
        let hash = hash_buffer(console, &rom_of(&case)).unwrap();
        assert_eq!(hash, case["expect"].as_str().unwrap(), "{}", case["name"]);
    }
}

#[test]
fn every_case_hashes_the_same_from_a_file_and_from_inside_an_archive() {
    let dir = tempfile::tempdir().unwrap();
    for (index, case) in cases().iter().enumerate() {
        let console = case["console"].as_u64().unwrap() as u32;
        assert_eq!(
            console_of(case["platform"].as_str().unwrap()),
            Some(console)
        );
        let rom = rom_of(case);
        let rom_path = dir.path().join(format!("rom{index}.bin"));
        std::fs::write(&rom_path, &rom).unwrap();
        let expect = case["expect"].as_str().unwrap();
        assert_eq!(
            hash_file(console, &rom_path).unwrap(),
            expect,
            "{}",
            case["name"]
        );
        for ext in ["zip", "7z", "rar"] {
            let work = tempfile::tempdir().unwrap();
            // A small file beside the ROM: the ROM is the largest one.
            let files: [(&str, &[u8]); 2] = [("readme.txt", b"hello"), ("inside.bin", &rom)];
            let path = support::archive(work.path(), ext, &files);
            assert_eq!(
                hash_rom(console, &path).unwrap(),
                expect,
                "{ext} {}",
                case["name"]
            );
        }
    }
}

/// The folder of the disc fixture.
fn disc_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/achievements/disc")
}

/// The disc of the fixtures hashes the same as a file and from inside a zip, a 7z and a RAR, and
/// the scratch folder it was unpacked in is left empty.
#[test]
fn a_disc_in_an_archive_hashes_like_the_disc() {
    let base = disc_dir();
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(base.join("disc.json")).unwrap()).unwrap();
    let console = doc["console"].as_u64().unwrap() as u32;
    let expect = doc["expect"].as_str().unwrap();
    assert_eq!(console_of(doc["platform"].as_str().unwrap()), Some(console));
    let cue = std::fs::read(base.join("psx.cue")).unwrap();
    let bin = std::fs::read(base.join("psx.bin")).unwrap();
    assert_eq!(hash_file(console, &base.join("psx.cue")).unwrap(), expect);
    for ext in ["zip", "7z", "rar"] {
        let work = tempfile::tempdir().unwrap();
        let scratch = work.path().join("scratch");
        let files: [(&str, &[u8]); 2] = [("game/psx.bin", &bin), ("game/psx.cue", &cue)];
        let path = support::archive(work.path(), ext, &files);
        let got = hash_rom_in(console, &path, &scratch).unwrap();
        assert_eq!(got, expect, "{ext}");
        assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0, "{ext}");
    }
}

/// A disc cannot be unpacked into a folder that cannot be made, and the same disc is rejected
/// by rcheevos as the game of another console, through the same path.
#[test]
fn a_disc_that_cannot_be_unpacked_fails_cleanly() {
    let base = disc_dir();
    let cue = std::fs::read(base.join("psx.cue")).unwrap();
    let bin = std::fs::read(base.join("psx.bin")).unwrap();
    let work = tempfile::tempdir().unwrap();
    let files: [(&str, &[u8]); 2] = [("psx.bin", &bin), ("psx.cue", &cue)];
    let path = support::archive(work.path(), "rar", &files);
    // A file where the scratch folder should be: it cannot be created.
    let blocked = work.path().join("blocked");
    std::fs::write(&blocked, b"x").unwrap();
    assert_eq!(
        hash_archive(12, &path, &blocked.join("inner")),
        Err(HashFailure::Unreadable)
    );
    assert_eq!(
        hash_archive(40, &path, &work.path().join("scratch")),
        Err(HashFailure::Rejected)
    );
}

#[test]
fn a_rom_that_is_not_of_the_console_is_rejected() {
    // An N64 ROM starts with one of three magic words; this does not.
    assert_eq!(hash_buffer(2, &[0u8; 8192]), Err(HashFailure::Rejected));
}

#[test]
fn containers_and_missing_files_fail_with_their_own_code() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["game.7z", "game.rar", "game.zip"] {
        let broken = dir.path().join(name);
        std::fs::write(&broken, b"not an archive").unwrap();
        assert_eq!(hash_rom(4, &broken), Err(HashFailure::Container), "{name}");
    }
    assert_eq!(
        hash_rom(4, &dir.path().join("nothing.gb")),
        Err(HashFailure::Unreadable)
    );
    let empty_zip = dir.path().join("empty.zip");
    zip::ZipWriter::new(std::fs::File::create(&empty_zip).unwrap())
        .finish()
        .unwrap();
    assert_eq!(hash_rom(4, &empty_zip), Err(HashFailure::Container));
}

#[test]
fn platforms_without_a_console_have_none() {
    assert_eq!(console_of("steam"), None);
    assert_eq!(console_of("switch"), None);
    assert_eq!(console_of("psx"), Some(12));
}
