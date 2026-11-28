//! The RetroAchievements hash through rcheevos: the cases of `fixtures/achievements/hashes.json`
//! (ROMs made from a recipe, expected hashes worked out apart with Python's hashlib), from a
//! buffer, from a file and from a zip.

#![allow(clippy::unwrap_used)]
use std::io::Write;
use std::path::PathBuf;

use serde_json::Value;
use zl_achievements::{console_of, hash_buffer, hash_file, hash_rom, HashFailure};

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
fn every_case_hashes_the_same_from_a_file_and_from_a_zip() {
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
        let zip_path = dir.path().join(format!("rom{index}.zip"));
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        zip.start_file("inside.bin", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&rom).unwrap();
        zip.finish().unwrap();
        assert_eq!(
            hash_rom(console, &zip_path).unwrap(),
            expect,
            "zip {}",
            case["name"]
        );
    }
}

#[test]
fn a_rom_that_is_not_of_the_console_is_rejected() {
    // An N64 ROM starts with one of three magic words; this does not.
    assert_eq!(hash_buffer(2, &[0u8; 8192]), Err(HashFailure::Rejected));
}

#[test]
fn containers_and_missing_files_fail_with_their_own_code() {
    let dir = tempfile::tempdir().unwrap();
    let seven = dir.path().join("game.7z");
    std::fs::write(&seven, b"7z").unwrap();
    assert_eq!(hash_rom(4, &seven), Err(HashFailure::Container));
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
