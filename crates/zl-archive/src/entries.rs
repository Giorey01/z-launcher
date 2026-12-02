//! Looking inside an archive without extracting it to a folder: the list of its files, and one
//! file read into memory. Works on `.zip`, `.7z` and `.rar` (the first volume of a set), chosen by
//! the extension like [`crate::ArchiveExtractor`].

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex};

use sevenz_rust2::{ArchiveReader, EntryDecision, Password};

use crate::{rar, ArchiveError};

/// One file of an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryInfo {
    /// Path inside the archive.
    pub name: String,
    /// Declared size of the file once extracted.
    pub size: u64,
}

/// The lower-case extension of `path`.
fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Lists the files (not the folders) of the archive at `path`, from its headers.
pub fn list(path: &Path, password: Option<&str>) -> Result<Vec<EntryInfo>, ArchiveError> {
    if !path.is_file() {
        return Err(ArchiveError::NotFound(path.to_path_buf()));
    }
    match extension(path).as_str() {
        "zip" => list_zip(path),
        "7z" => list_7z(path, password),
        "rar" => Ok(rar::members(path, password)?
            .into_iter()
            .map(|m| EntryInfo {
                name: m.name,
                size: m.size,
            })
            .collect()),
        other => Err(ArchiveError::UnsupportedFormat(other.to_string())),
    }
}

/// The files of a zip.
fn list_zip(path: &Path) -> Result<Vec<EntryInfo>, ArchiveError> {
    let mut zip = zip::ZipArchive::new(File::open(path)?)?;
    let mut files = Vec::new();
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index)?;
        if !entry.is_dir() {
            files.push(EntryInfo {
                name: entry.name().to_string(),
                size: entry.size(),
            });
        }
    }
    Ok(files)
}

/// The files of a 7z.
fn list_7z(path: &Path, password: Option<&str>) -> Result<Vec<EntryInfo>, ArchiveError> {
    let archive = sevenz_rust2::Archive::open_with_password(path, &seven_password(password))?;
    Ok(archive
        .files
        .iter()
        .filter(|f| !f.is_directory())
        .map(|f| EntryInfo {
            name: f.name().to_string(),
            size: f.size(),
        })
        .collect())
}

/// The 7z password, empty when there is none.
fn seven_password(password: Option<&str>) -> Password {
    password.map_or_else(Password::empty, Password::from)
}

/// Reads the file `name` of the archive at `path` into memory, at most `max_bytes` bytes of it
/// (a file whose real size exceeds what its header declares cannot fill the memory). A name the
/// archive does not hold is [`ArchiveError::NotFound`].
pub fn read_entry(
    path: &Path,
    name: &str,
    password: Option<&str>,
    max_bytes: u64,
) -> Result<Vec<u8>, ArchiveError> {
    if !path.is_file() {
        return Err(ArchiveError::NotFound(path.to_path_buf()));
    }
    let found = match extension(path).as_str() {
        "zip" => read_zip(path, name, password, max_bytes)?,
        "7z" => read_7z(path, name, password, max_bytes)?,
        "rar" => read_rar(path, name, password, max_bytes)?,
        other => return Err(ArchiveError::UnsupportedFormat(other.to_string())),
    };
    found.ok_or_else(|| ArchiveError::NotFound(name.into()))
}

/// One file of a zip.
fn read_zip(
    path: &Path,
    name: &str,
    password: Option<&str>,
    max_bytes: u64,
) -> Result<Option<Vec<u8>>, ArchiveError> {
    let mut zip = zip::ZipArchive::new(File::open(path)?)?;
    let Some(index) = zip.index_for_name(name) else {
        return Ok(None);
    };
    let entry = match password {
        Some(pwd) => zip.by_index_decrypt(index, pwd.as_bytes())?,
        None => zip.by_index(index)?,
    };
    let mut data = Vec::new();
    entry.take(max_bytes).read_to_end(&mut data)?;
    Ok(Some(data))
}

/// One file of a 7z.
fn read_7z(
    path: &Path,
    name: &str,
    password: Option<&str>,
    max_bytes: u64,
) -> Result<Option<Vec<u8>>, ArchiveError> {
    let mut reader = ArchiveReader::new(File::open(path)?, seven_password(password))?;
    let mut found = None;
    reader.for_each_entries_with_decision(|entry, data| {
        if entry.is_directory() || entry.name() != name {
            return Ok(EntryDecision::Continue);
        }
        let mut bytes = Vec::new();
        data.take(max_bytes).read_to_end(&mut bytes)?;
        found = Some(bytes);
        Ok(EntryDecision::Stop)
    })?;
    Ok(found)
}

/// One file of a RAR set.
fn read_rar(
    path: &Path,
    name: &str,
    password: Option<&str>,
    max_bytes: u64,
) -> Result<Option<Vec<u8>>, ArchiveError> {
    let kept = Arc::new(Mutex::new(Vec::new()));
    let mut found = false;
    rar::stream(path, password, |member| {
        if found || member.name != name {
            return Ok(None);
        }
        found = true;
        Ok(Some(Box::new(Capture {
            into: kept.clone(),
            left: max_bytes,
        })))
    })?;
    let bytes = std::mem::take(&mut *kept.lock().unwrap_or_else(|e| e.into_inner()));
    Ok(found.then_some(bytes))
}

/// A writer that keeps what it is given, up to a limit, and drops the rest.
struct Capture {
    /// Where the bytes are kept.
    into: Arc<Mutex<Vec<u8>>>,
    /// Bytes still accepted.
    left: u64,
}

impl std::io::Write for Capture {
    /// Keeps the part of `buf` that fits; says it took all of it so the decoder goes on.
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let keep = usize::try_from(self.left).map_or(buf.len(), |l| l.min(buf.len()));
        self.into
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend_from_slice(&buf[..keep]);
        self.left -= keep as u64;
        Ok(buf.len())
    }

    /// Nothing is buffered.
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
