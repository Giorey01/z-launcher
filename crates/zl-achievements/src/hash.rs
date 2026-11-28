//! The RetroAchievements hash of a ROM (RF-53), by the rules of rcheevos: a cartridge hashes as
//! the MD5 of its content without the copier or loader header, a disc as the MD5 of its boot
//! files, and so on per console. A zip with one ROM in it hashes the ROM inside.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use thiserror::Error;
use zl_config::achievements::MAX_ZIPPED_ROM_BYTES;

use crate::ffi;

/// Why a game could not be hashed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HashFailure {
    /// The file cannot be read.
    #[error("the file cannot be read")]
    Unreadable,
    /// rcheevos does not recognise the content as a game of that console (wrong console, a
    /// damaged dump, or a format it does not read, such as a CHD).
    #[error("not a game of that console")]
    Rejected,
    /// A container the hasher does not open (7z, rar) or a zip with no ROM in it.
    #[error("unsupported container")]
    Container,
    /// A zipped ROM larger than the limit.
    #[error("too large")]
    TooLarge,
}

impl HashFailure {
    /// Stable code stored in the database and sent to the app.
    pub fn code(self) -> &'static str {
        match self {
            HashFailure::Unreadable => "unreadable",
            HashFailure::Rejected => "rejected",
            HashFailure::Container => "container",
            HashFailure::TooLarge => "too_large",
        }
    }
}

/// The hash of `data` as a ROM of the RetroAchievements console `console`.
pub fn hash_buffer(console: u32, data: &[u8]) -> Result<String, HashFailure> {
    ffi::from_buffer(console, data).ok_or(HashFailure::Rejected)
}

/// The hash of the file at `path` as a game of `console`; discs and playlists are read by
/// rcheevos itself.
pub fn hash_file(console: u32, path: &Path) -> Result<String, HashFailure> {
    File::open(path).map_err(|_| HashFailure::Unreadable)?;
    ffi::from_file(console, path).ok_or(HashFailure::Rejected)
}

/// The hash of a game's main file: a `.zip` is opened and its largest file hashed from memory,
/// anything else goes to [`hash_file`]. 7z and rar are [`HashFailure::Container`].
pub fn hash_rom(console: u32, path: &Path) -> Result<String, HashFailure> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "zip" => hash_zip(console, path),
        "7z" | "rar" => Err(HashFailure::Container),
        _ => hash_file(console, path),
    }
}

/// The hash of the largest file of the zip at `path`.
fn hash_zip(console: u32, path: &Path) -> Result<String, HashFailure> {
    let file = File::open(path).map_err(|_| HashFailure::Unreadable)?;
    let mut archive = zip::ZipArchive::new(file).map_err(|_| HashFailure::Container)?;
    let mut best: Option<(usize, u64)> = None;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| HashFailure::Container)?;
        if !entry.is_dir() && best.is_none_or(|(_, size)| entry.size() > size) {
            best = Some((index, entry.size()));
        }
    }
    let (index, size) = best.ok_or(HashFailure::Container)?;
    if size > MAX_ZIPPED_ROM_BYTES {
        return Err(HashFailure::TooLarge);
    }
    let entry = archive
        .by_index(index)
        .map_err(|_| HashFailure::Container)?;
    let mut data = Vec::with_capacity(usize::try_from(size).unwrap_or(0));
    entry
        .take(MAX_ZIPPED_ROM_BYTES)
        .read_to_end(&mut data)
        .map_err(|_| HashFailure::Unreadable)?;
    hash_buffer(console, &data)
}
