//! Helpers of the hash tests: archives written on the fly around the bytes of a ROM or a disc.
#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::path::Path;

/// A RAR 4 archive with the files stored uncompressed (method 0x30), written by hand: the marker,
/// the main header, then one file header and its data per file (a folder is a name with `None`).
/// Headers carry the low half of their CRC32 and every file its CRC32, which the reader checks.
pub fn stored_rar4(files: &[(&str, Option<&[u8]>)]) -> Vec<u8> {
    /// One block: CRC16 of the rest, type, flags, total size, body.
    fn block(kind: u8, flags: u16, body: &[u8]) -> Vec<u8> {
        let mut head = vec![kind];
        head.extend_from_slice(&flags.to_le_bytes());
        head.extend_from_slice(&u16::try_from(7 + body.len()).unwrap().to_le_bytes());
        head.extend_from_slice(body);
        let crc = (crc32fast::hash(&head) & 0xFFFF) as u16;
        let mut out = crc.to_le_bytes().to_vec();
        out.extend_from_slice(&head);
        out
    }
    let mut out = b"Rar!\x1a\x07\x00".to_vec();
    out.extend(block(0x73, 0, &[0; 6]));
    for (name, data) in files {
        let payload = data.unwrap_or_default();
        let size = u32::try_from(payload.len()).unwrap().to_le_bytes();
        let mut body = [size, size].concat();
        body.push(2);
        body.extend_from_slice(&crc32fast::hash(payload).to_le_bytes());
        body.extend_from_slice(&0x5A21_0000u32.to_le_bytes());
        body.extend_from_slice(&[29, 0x30]);
        body.extend_from_slice(&u16::try_from(name.len()).unwrap().to_le_bytes());
        body.extend_from_slice(&if data.is_some() { 0x20u32 } else { 0x10 }.to_le_bytes());
        body.extend_from_slice(name.as_bytes());
        let flags = 0x8000 | if data.is_some() { 0 } else { 0xE0 };
        out.extend(block(0x74, flags, &body));
        out.extend_from_slice(payload);
    }
    out.extend_from_slice(&[0xC4, 0x3D, 0x7B, 0x00, 0x40, 0x07, 0x00]);
    out
}

/// Writes `files` (name, content) as `archive.<ext>` in `dir` and returns its path. `ext` is
/// `zip`, `7z` or `rar`.
pub fn archive(dir: &Path, ext: &str, files: &[(&str, &[u8])]) -> std::path::PathBuf {
    let path = dir.join(format!("archive.{ext}"));
    match ext {
        "zip" => {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (name, data) in files {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(data).unwrap();
            }
            zip.finish().unwrap();
        }
        "7z" => {
            let src = dir.join(format!("src-{ext}"));
            for (name, data) in files {
                std::fs::create_dir_all(src.join(name).parent().unwrap()).unwrap();
                std::fs::write(src.join(name), data).unwrap();
            }
            sevenz_rust2::compress_to_path(&src, &path).unwrap();
        }
        "rar" => {
            let listed: Vec<(&str, Option<&[u8]>)> =
                files.iter().map(|(n, d)| (*n, Some(*d))).collect();
            std::fs::write(&path, stored_rar4(&listed)).unwrap();
        }
        other => panic!("no writer for {other}"),
    }
    path
}
