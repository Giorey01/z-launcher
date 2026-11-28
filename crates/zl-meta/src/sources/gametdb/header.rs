//! The game id a disc, a cartridge or a container carries in its first bytes: the key of GameTDB.
//!
//! The reader is pure: it takes anything that reads and seeks, so the cases are byte fixtures
//! (`fixtures/gametdb/headers.json`, generated independently of this code). A file that is not
//! what its extension says, or that is too short, gives `None`; the caller then falls back to the
//! name. The facts of each layout are named next to the function that reads it.
//!
//! GameCube and Wii discs keep their id at 0 (6 characters) and are told apart from other files
//! by a magic word; the same 0x20 bytes are found at a fixed place inside the RVZ, WIA, WBFS and
//! CISO containers, and in the first block of a GCZ. A DS cartridge keeps a 4-character game code
//! at 0x0C and a logo checksum at 0x15C. A 3DS image holds an NCCH whose product code
//! (`CTR-P-XXXX`) ends with the 4 characters; a Wii U disc starts with `WUP-P-XXXX`.

use std::io::{Read, Seek, SeekFrom};

use super::dumps::Dump;
use super::ps3;
use flate2::read::ZlibDecoder;

/// Wii disc magic word, at 0x18 of the disc header.
const WII_MAGIC: [u8; 4] = [0x5D, 0x1C, 0x9E, 0xA3];

/// GameCube disc magic word, at 0x1C of the disc header.
const GC_MAGIC: [u8; 4] = [0xC2, 0x33, 0x9F, 0x3D];

/// Magic of a GCZ file (little endian `0xB10BC001`).
const GCZ_MAGIC: [u8; 4] = [0x01, 0xC0, 0x0B, 0xB1];

/// Sector sizes of a WBFS file, as the shift of a power of two (512 bytes to 32 KiB).
const WBFS_SECTOR_SHIFTS: std::ops::RangeInclusive<u8> = 9..=15;

/// Most bytes of the first block of a GCZ file that are read (blocks are 32 KiB in practice).
const GCZ_BLOCK_MAX_BYTES: usize = 1 << 20;

/// Bytes of a disc header that hold the id and the magic words.
const DISC_HEAD: usize = 0x20;

/// Where the disc header copy sits in a WIA or RVZ file.
const WIA_HEAD_AT: u64 = 0x58;

/// Where the disc data starts in a CISO file (after its block map).
const CISO_DATA_AT: u64 = 0x8000;

/// Bytes of the GCZ file header; the block pointers follow it.
const GCZ_HEAD: u64 = 0x20;

/// Flag of a GCZ block pointer: the block is stored, not compressed.
const GCZ_STORED: u64 = 1 << 63;

/// Logo checksum of a DS header (little endian `0xCF56`), at 0x15C.
const NDS_LOGO_CRC: [u8; 2] = [0x56, 0xCF];

/// `len` bytes at `at`, `None` when the file is shorter.
pub(super) fn bytes_at<R: Read + Seek>(r: &mut R, at: u64, len: usize) -> Option<Vec<u8>> {
    r.seek(SeekFrom::Start(at)).ok()?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).ok()?;
    Some(buf)
}

/// A little-endian number of `N` bytes at `at`.
fn le_at<R: Read + Seek, const N: usize>(r: &mut R, at: u64) -> Option<u64> {
    let bytes = bytes_at(r, at, N)?;
    Some(
        bytes
            .iter()
            .rev()
            .fold(0u64, |acc, b| (acc << 8) | u64::from(*b)),
    )
}

/// The id of a disc header (6 printable characters) when its magic word is there.
fn disc_header_id(head: &[u8]) -> Option<String> {
    if head.len() < DISC_HEAD || (head[0x18..0x1C] != WII_MAGIC && head[0x1C..0x20] != GC_MAGIC) {
        return None;
    }
    printable(&head[..6])
}

/// The text of `bytes` when every byte is a letter or a digit.
fn printable(bytes: &[u8]) -> Option<String> {
    bytes
        .iter()
        .all(u8::is_ascii_alphanumeric)
        .then(|| String::from_utf8_lossy(bytes).into_owned())
}

/// The id of a GameCube or Wii disc, in a plain image or inside a container.
fn disc_id<R: Read + Seek>(r: &mut R) -> Option<String> {
    let magic = bytes_at(r, 0, 4)?;
    let head_at = match magic.as_slice() {
        b"CISO" => ciso_head(r)?,
        b"WBFS" => wbfs_head(r)?,
        b"WIA\x01" | b"RVZ\x01" => WIA_HEAD_AT,
        m if m == GCZ_MAGIC => return disc_header_id(&gcz_first_block(r)?),
        _ => 0,
    };
    disc_header_id(&bytes_at(r, head_at, DISC_HEAD)?)
}

/// Where a CISO file keeps the disc header: at the start of its data, when the first block of
/// the map is present.
fn ciso_head<R: Read + Seek>(r: &mut R) -> Option<u64> {
    (bytes_at(r, 8, 1)?[0] == 1).then_some(CISO_DATA_AT)
}

/// Where a WBFS file keeps the disc header: one hard-disc sector in, when the first disc slot is
/// used. The sector size is `1 << shift` with the shift at byte 8 of the file.
fn wbfs_head<R: Read + Seek>(r: &mut R) -> Option<u64> {
    let shift = bytes_at(r, 8, 1)?[0];
    let used = bytes_at(r, 12, 1)?[0] != 0;
    (used && WBFS_SECTOR_SHIFTS.contains(&shift)).then(|| 1u64 << shift)
}

/// The first 0x20 bytes of the disc stored in block 0 of a GCZ file.
fn gcz_first_block<R: Read + Seek>(r: &mut R) -> Option<Vec<u8>> {
    let total = le_at::<_, 8>(r, 8)?;
    let blocks = le_at::<_, 4>(r, 0x1C)?;
    let first = le_at::<_, 8>(r, GCZ_HEAD)?;
    let next = if blocks > 1 {
        le_at::<_, 8>(r, GCZ_HEAD + 8)?
    } else {
        total
    };
    let data_at = GCZ_HEAD + blocks * 12;
    let start = first & !GCZ_STORED;
    let len = usize::try_from((next & !GCZ_STORED).checked_sub(start)?).ok()?;
    if len == 0 || len > GCZ_BLOCK_MAX_BYTES {
        return None;
    }
    let block = bytes_at(r, data_at + start, len)?;
    if first & GCZ_STORED != 0 {
        return Some(block.into_iter().take(DISC_HEAD).collect());
    }
    let mut out = vec![0u8; DISC_HEAD];
    ZlibDecoder::new(block.as_slice())
        .read_exact(&mut out)
        .ok()?;
    Some(out)
}

/// The game code of a DS cartridge or image.
fn nds_id<R: Read + Seek>(r: &mut R) -> Option<String> {
    let head = bytes_at(r, 0, 0x160)?;
    if head[0x15C..0x15E] != NDS_LOGO_CRC {
        return None;
    }
    printable(&head[0x0C..0x10])
}

/// The product code of the NCCH at `at`: the 4 characters after `CTR-P-`, `None` when there is no
/// NCCH there.
fn ncch_code<R: Read + Seek>(r: &mut R, at: u64) -> Option<String> {
    if bytes_at(r, at + 0x100, 4)? != b"NCCH" {
        return None;
    }
    let code = bytes_at(r, at + 0x150, 10)?;
    let text = std::str::from_utf8(&code).ok()?;
    let id = text.strip_prefix("CTR-")?.get(2..6)?;
    printable(id.as_bytes())
}

/// The product code of a 3DS cartridge image (an NCSD wrapping an NCCH) or of a bare NCCH.
fn n3ds_id<R: Read + Seek>(r: &mut R) -> Option<String> {
    if bytes_at(r, 0x100, 4)? == b"NCSD" {
        let units = le_at::<_, 4>(r, 0x120)?;
        return ncch_code(r, units * 0x200);
    }
    ncch_code(r, 0)
}

/// The product code of a Wii U disc image: `WUP-P-XXXX` at its start.
fn wiiu_id<R: Read + Seek>(r: &mut R) -> Option<String> {
    let head = bytes_at(r, 0, 10)?;
    let code = head.strip_prefix(b"WUP-")?.get(2..6)?;
    printable(code)
}

/// The id of an installed Wii U title from its `meta/meta.xml`: the 4 characters of the product
/// code (`WUP-P-ASBE`) and the last 2 numbers of the company code (`0041`), as the dump lists it.
pub fn meta_xml_id(xml: &str) -> Option<String> {
    let product = element(xml, "product_code")?;
    let company = element(xml, "company_code")?;
    let code = product.strip_prefix("WUP-")?.get(2..6)?;
    let maker = company.get(company.len().checked_sub(2)?..)?;
    let valid = printable(code.as_bytes()).is_some() && maker.bytes().all(|b| b.is_ascii_digit());
    valid.then(|| format!("{code}{maker}"))
}

/// The trimmed text of the first `<name ...>text</name>` of `xml`.
fn element<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let open = xml.find(&format!("<{name}"))?;
    let start = open + xml[open..].find('>')? + 1;
    let end = start + xml[start..].find(&format!("</{name}>"))?;
    Some(xml[start..end].trim())
}

/// The game id in the file `r` of a platform whose GameTDB dump is `dump`, `None` when the file
/// carries none this reader knows.
pub fn game_id<R: Read + Seek>(dump: Dump, r: &mut R) -> Option<String> {
    match dump {
        Dump::Wii => disc_id(r),
        Dump::Ds => nds_id(r),
        Dump::N3ds => n3ds_id(r),
        Dump::WiiU => wiiu_id(r),
        Dump::Ps3 => ps3::iso_serial(r),
    }
}
