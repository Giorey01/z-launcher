//! The RetroAchievements hash of a ROM (RF-53), by the rules of rcheevos: a cartridge hashes as
//! the MD5 of its content without the copier or loader header, a disc as the MD5 of its boot
//! files, and so on per console. A game in a zip, 7z or RAR hashes the same as outside: the ROM
//! is read into memory, a disc is unpacked into a scratch folder for rcheevos to read.

use std::fs::File;
use std::path::Path;

use thiserror::Error;
use zl_archive::{ArchiveError, ArchiveExtractor, EntryInfo};
use zl_config::achievements::{
    DISC_ENTRY_EXTENSIONS, MAX_ARCHIVED_DISC_BYTES, MAX_ZIPPED_ROM_BYTES,
};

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
    /// An archive that cannot be opened (damaged, encrypted, of a kind the reader does not know)
    /// or holds no file.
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

/// The hash of a game's main file, with `std::env::temp_dir()` as the place to unpack a disc
/// from an archive (see [`hash_rom_in`]; on Android the app should give its own folder).
pub fn hash_rom(console: u32, path: &Path) -> Result<String, HashFailure> {
    hash_rom_in(console, path, &std::env::temp_dir())
}

/// The hash of a game's main file: a `.zip`, `.7z` or `.rar` is opened and what is inside is
/// hashed (see [`hash_archive`]), anything else goes to [`hash_file`]. `scratch` is a folder
/// where a disc inside an archive may be unpacked for the time of the hash.
pub fn hash_rom_in(console: u32, path: &Path, scratch: &Path) -> Result<String, HashFailure> {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "zip" | "7z" | "rar" => hash_archive(console, path, scratch),
        _ => hash_file(console, path),
    }
}

/// Maps the failure of the archive reader to what the app can tell the user.
fn archive_failure(err: ArchiveError) -> HashFailure {
    match err {
        ArchiveError::NotFound(_) | ArchiveError::IoError(_) => HashFailure::Unreadable,
        _ => HashFailure::Container,
    }
}

/// The disc file rcheevos should open among the entries of an archive, if it holds a disc: the
/// first entry with the most preferred of `DISC_ENTRY_EXTENSIONS`.
fn disc_entry(entries: &[EntryInfo]) -> Option<&EntryInfo> {
    DISC_ENTRY_EXTENSIONS.iter().find_map(|wanted| {
        entries.iter().find(|e| {
            e.name
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(wanted))
        })
    })
}

/// The hash of the game inside the archive at `path`. An archive that holds a disc (a cue sheet,
/// a GDI or an ISO) is unpacked into a folder of its own under `scratch` and the disc hashed as
/// a file; otherwise the largest file is the ROM and is hashed from memory.
pub fn hash_archive(console: u32, path: &Path, scratch: &Path) -> Result<String, HashFailure> {
    let entries = zl_archive::list(path, None).map_err(archive_failure)?;
    if let Some(disc) = disc_entry(&entries) {
        return hash_disc(console, path, scratch, disc, &entries);
    }
    let rom = entries
        .iter()
        .max_by_key(|e| e.size)
        .ok_or(HashFailure::Container)?;
    if rom.size > MAX_ZIPPED_ROM_BYTES {
        return Err(HashFailure::TooLarge);
    }
    let data = zl_archive::read_entry(path, &rom.name, None, MAX_ZIPPED_ROM_BYTES)
        .map_err(archive_failure)?;
    hash_buffer(console, &data)
}

/// Unpacks every file of the archive (the tracks sit next to the cue sheet) and hashes the disc
/// file `disc` the way rcheevos does for a disc on the storage.
fn hash_disc(
    console: u32,
    path: &Path,
    scratch: &Path,
    disc: &EntryInfo,
    entries: &[EntryInfo],
) -> Result<String, HashFailure> {
    let total: u64 = entries.iter().map(|e| e.size).sum();
    if total > MAX_ARCHIVED_DISC_BYTES {
        return Err(HashFailure::TooLarge);
    }
    std::fs::create_dir_all(scratch).map_err(|_| HashFailure::Unreadable)?;
    let folder = tempfile::tempdir_in(scratch).map_err(|_| HashFailure::Unreadable)?;
    ArchiveExtractor::extract(path, folder.path(), None).map_err(archive_failure)?;
    hash_file(console, &folder.path().join(&disc.name))
}
