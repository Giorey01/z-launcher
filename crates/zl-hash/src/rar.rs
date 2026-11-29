//! Hashing every entry of a RAR, decompressed on the fly by the pure-Rust `rars` reader: each
//! entry is written into a sink that feeds the digests, so nothing reaches the disk. Only a RAR
//! in one file is read; a member split over volumes fails as a whole.

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use rars::{Archive, ArchiveReadOptions, ArchiveReader, ExtractedEntryMeta};
use zl_archive::{ArchiveError, ArchiveFailure};

use crate::error::HashError;
use crate::stream::{non_empty, Limits, PushHash};
use crate::{Container, FileHashes};

/// What the walk found so far, shared with the entry sinks.
struct Walk {
    /// What was hashed so far.
    out: FileHashes,
    /// Why the walk was cut short, when it was not the reader's own error.
    failure: Option<HashError>,
}

/// The walk, shared between the extraction callback and the sinks it opens.
type Shared = Arc<Mutex<Walk>>;

/// Locks the walk; a poisoned lock still holds usable counts.
fn lock(shared: &Shared) -> MutexGuard<'_, Walk> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// Maps the failure of the RAR reader to the code the user can act on.
fn rar_error(err: rars::Error) -> HashError {
    match ArchiveError::from(err) {
        ArchiveError::IoError(io) => HashError::from_read(io),
        other => match other.failure() {
            ArchiveFailure::Password => HashError::Password,
            ArchiveFailure::Damaged => HashError::Damaged,
            _ => HashError::Unsupported,
        },
    }
}

/// The digests of one entry as its bytes are written; they join the walk when the reader is
/// done with the entry (the sink is dropped).
struct EntrySink {
    /// The running digests, `None` once the entry went over the size limit.
    push: Option<PushHash>,
    /// The walk.
    shared: Shared,
}

impl Write for EntrySink {
    /// Feeds the bytes; an entry over the limit is dropped and its bytes ignored.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(push) = &mut self.push {
            if push.feed(buf).is_err() {
                self.push = None;
                lock(&self.shared).out.skipped += 1;
            }
        }
        Ok(buf.len())
    }

    /// Nothing is buffered.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for EntrySink {
    /// The entry is complete: its digests join the walk.
    fn drop(&mut self) {
        let Some(push) = self.push.take() else { return };
        let mut walk = lock(&self.shared);
        match push.finish() {
            Ok(item) => walk.out.entries.push(item),
            Err(_) => walk.out.skipped += 1,
        }
    }
}

/// The name of an entry as the library shows it: forward slashes, lossy UTF-8.
fn entry_name(meta: &ExtractedEntryMeta) -> String {
    String::from_utf8_lossy(&meta.name).replace('\\', "/")
}

/// The unpacked size each entry declares, by its stored name.
fn declared_sizes(archive: &Archive) -> HashMap<Vec<u8>, u64> {
    archive
        .members()
        .map(|m| (m.meta.name_bytes().to_vec(), m.meta.unpacked_size))
        .collect()
}

/// The sink for the entry `meta`, or why the walk stops: the stop request or the entry limit.
fn open_entry(
    meta: &ExtractedEntryMeta,
    sizes: &HashMap<Vec<u8>, u64>,
    shared: &Shared,
    (limits, stop): (&Limits, &dyn Fn() -> bool),
) -> rars::Result<Box<dyn Write>> {
    let mut walk = lock(shared);
    if stop() {
        walk.failure = Some(HashError::Cancelled);
        return Err(io::Error::other("cancelled").into());
    }
    if meta.is_directory {
        return Ok(Box::new(io::sink()));
    }
    if walk.out.entries.len() + walk.out.skipped as usize >= limits.max_entries {
        walk.out.truncated = true;
        return Err(io::Error::other("entry limit").into());
    }
    let size = sizes.get(meta.name_bytes()).copied().unwrap_or(0);
    if size > limits.max_entry_bytes {
        walk.out.skipped += 1;
        return Ok(Box::new(io::sink()));
    }
    let push = PushHash::new(&entry_name(meta), size, limits.max_entry_bytes);
    Ok(Box::new(EntrySink {
        push: Some(push),
        shared: shared.clone(),
    }))
}

/// Hashes the files of a RAR (`size` is the archive's own size). An entry too large is left out
/// and counted; an encrypted, damaged or split archive fails as a whole.
pub(crate) fn hash_rar(
    path: &Path,
    size: u64,
    limits: &Limits,
    stop: &dyn Fn() -> bool,
) -> Result<FileHashes, HashError> {
    if size > limits.max_archive_bytes {
        return Err(HashError::TooLarge);
    }
    let archive = ArchiveReader::read_path(path).map_err(rar_error)?;
    let sizes = declared_sizes(&archive);
    let shared: Shared = Arc::new(Mutex::new(Walk {
        out: FileHashes {
            container: Container::Rar,
            entries: Vec::new(),
            skipped: 0,
            truncated: false,
        },
        failure: None,
    }));
    let result = archive.extract_to_with_options(ArchiveReadOptions::new(), |meta| {
        open_entry(meta, &sizes, &shared, (limits, stop))
    });
    let mut walk = lock(&shared);
    if let Some(failure) = walk.failure.take() {
        return Err(failure);
    }
    match result {
        Err(_) if walk.out.truncated => {}
        Err(err) => return Err(rar_error(err)),
        Ok(()) => {}
    }
    non_empty(std::mem::replace(
        &mut walk.out,
        FileHashes {
            container: Container::Rar,
            entries: Vec::new(),
            skipped: 0,
            truncated: false,
        },
    ))
}
