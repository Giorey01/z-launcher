//! The serial of a PlayStation 3 game: from the `PARAM.SFO` inside a disc image (an ISO 9660
//! file system), from a `PARAM.SFO` file of a game folder, or, failing both, from a serial written
//! in the file name (`Game [BLES01234].iso`).
//!
//! Layout facts: an ISO 9660 image has its primary volume descriptor at sector 16 (2048-byte
//! sectors), starting with `01 "CD001"`, and a 34-byte record of the root directory at byte 156;
//! a directory record gives the first sector (4 bytes little endian at 2) and the size (at 10) of
//! its extent, a flags byte at 25 (bit 1 = directory) and its name after a length byte at 32.
//! A `PARAM.SFO` starts with `\0PSF`, holds the offset of the key table (at 8), of the data table
//! (at 12) and the number of entries (at 16), each entry being 16 bytes: key offset (2), format
//! (2), length (4), size (4), data offset (4). The `TITLE_ID` entry is the 9-character serial.

use std::io::{Read, Seek};
use std::sync::LazyLock;

use regex::Regex;

use super::header::bytes_at;

/// Bytes of a sector of the image.
const SECTOR: u64 = 2048;

/// Sector of the primary volume descriptor.
const PVD_SECTOR: u64 = 16;

/// Most bytes read of a directory or of a `PARAM.SFO` (they are a few hundred bytes in practice).
const READ_MAX: u64 = 64 * 1024;

/// Characters of a serial: four letters then five digits.
const SERIAL_LEN: usize = 9;

/// A serial written in a file name, bounded by anything that is not a letter or a digit.
static NAME_SERIAL: LazyLock<Regex> =
    LazyLock::new(
        || match Regex::new(r"(?:^|[^A-Za-z0-9])([A-Z]{4}[0-9]{5})(?:[^A-Za-z0-9]|$)") {
            Ok(re) => re,
            Err(_) => unreachable!("static pattern is valid"),
        },
    );

/// One record of an ISO 9660 directory.
struct Record {
    /// Name as stored (`PARAM.SFO;1`).
    name: String,
    /// First sector of its data.
    extent: u64,
    /// Size of its data in bytes.
    size: u64,
    /// Whether it is a directory.
    dir: bool,
}

/// A little-endian number at `at` of `data`.
fn le(data: &[u8], at: usize, len: usize) -> Option<u64> {
    let part = data.get(at..at + len)?;
    Some(
        part.iter()
            .rev()
            .fold(0u64, |acc, b| (acc << 8) | u64::from(*b)),
    )
}

/// The record that starts at `at` of the directory bytes `dir`, with the length it takes.
fn record_at(dir: &[u8], at: usize) -> Option<(Record, usize)> {
    let len = usize::from(*dir.get(at)?);
    let name_len = usize::from(*dir.get(at + 32)?);
    let name = dir.get(at + 33..at + 33 + name_len)?;
    let record = Record {
        name: String::from_utf8_lossy(name).into_owned(),
        extent: le(dir, at + 2, 4)?,
        size: le(dir, at + 10, 4)?,
        dir: dir.get(at + 25)? & 2 != 0,
    };
    Some((record, len))
}

/// The record called `wanted` (`;1` version suffix ignored, case ignored) in the directory bytes.
fn find_record(dir: &[u8], wanted: &str, want_dir: bool) -> Option<Record> {
    let mut at = 0;
    while at < dir.len() {
        // A zero length pads to the next sector.
        let step = usize::from(dir[at]);
        if step == 0 {
            at = (at / SECTOR as usize + 1) * SECTOR as usize;
            continue;
        }
        let (record, len) = record_at(dir, at)?;
        let bare = record.name.split(';').next().unwrap_or_default();
        if record.dir == want_dir && bare.eq_ignore_ascii_case(wanted) {
            return Some(record);
        }
        at += len.max(1);
    }
    None
}

/// The extent of `record`, read.
fn read_extent<R: Read + Seek>(r: &mut R, record: &Record) -> Option<Vec<u8>> {
    let len = usize::try_from(record.size.min(READ_MAX)).ok()?;
    bytes_at(r, record.extent * SECTOR, len)
}

/// The serial of the PS3 game in an ISO 9660 image: the `TITLE_ID` of `PS3_GAME/PARAM.SFO`.
pub fn iso_serial<R: Read + Seek>(r: &mut R) -> Option<String> {
    let pvd = bytes_at(r, PVD_SECTOR * SECTOR, 190)?;
    if pvd[0] != 1 || &pvd[1..6] != b"CD001" {
        return None;
    }
    let (root, _) = record_at(&pvd, 156)?;
    let root_dir = read_extent(r, &root)?;
    let game = find_record(&root_dir, "PS3_GAME", true)?;
    let game_dir = read_extent(r, &game)?;
    let sfo = find_record(&game_dir, "PARAM.SFO", false)?;
    sfo_serial(&read_extent(r, &sfo)?)
}

/// The `TITLE_ID` of a `PARAM.SFO`, when it is a serial of the PS3.
pub fn sfo_serial(sfo: &[u8]) -> Option<String> {
    if sfo.get(..4)? != b"\0PSF" {
        return None;
    }
    let keys = usize::try_from(le(sfo, 8, 4)?).ok()?;
    let data = usize::try_from(le(sfo, 12, 4)?).ok()?;
    let count = usize::try_from(le(sfo, 16, 4)?).ok()?;
    for n in 0..count.min(64) {
        let entry = 20 + n * 16;
        let key_at = keys + usize::try_from(le(sfo, entry, 2)?).ok()?;
        let key = c_string(sfo.get(key_at..)?);
        if key == b"TITLE_ID" {
            let from = data + usize::try_from(le(sfo, entry + 12, 4)?).ok()?;
            return serial_of(c_string(sfo.get(from..)?));
        }
    }
    None
}

/// The bytes up to the first zero.
fn c_string(bytes: &[u8]) -> &[u8] {
    bytes.split(|b| *b == 0).next().unwrap_or_default()
}

/// The text of `bytes` when it is a serial: nine letters and digits, four letters first.
fn serial_of(bytes: &[u8]) -> Option<String> {
    let ok = bytes.len() == SERIAL_LEN
        && bytes[..4].iter().all(u8::is_ascii_alphabetic)
        && bytes[4..].iter().all(u8::is_ascii_digit);
    ok.then(|| String::from_utf8_lossy(bytes).to_ascii_uppercase())
}

/// The serial written in a file or folder name, `None` when there is none.
pub fn name_serial(name: &str) -> Option<String> {
    NAME_SERIAL
        .captures(name)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}
