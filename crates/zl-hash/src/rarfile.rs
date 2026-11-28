//! Hashing every entry of a RAR archive (or of the volume set it starts), decoded in pure Rust
//! through `zl-archive` and never written to disk.
//!
//! The RAR decoder pushes the bytes of each file into a writer, while the hashers pull. The two
//! meet in a bounded channel: a thread decodes, the caller's thread hashes and answers the stop
//! request between chunks. Dropping the receiving end is how the hashing side stops the decoder.

use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};

use zl_archive::rar::{self, Member};
use zl_archive::{ArchiveError, ArchiveFailure};

use crate::error::HashError;
use crate::stream::{non_empty, Limits, Push};
use crate::{Container, FileHashes};

/// What the decoding thread tells the hashing side.
enum Msg {
    /// A new file starts (the next chunks are its bytes).
    Begin(Member),
    /// The next bytes of the current file.
    Data(Vec<u8>),
}

/// The writer the RAR decoder fills for one file: every write becomes a message.
struct ChannelWriter {
    /// The way to the hashing side.
    tx: SyncSender<Msg>,
}

impl Write for ChannelWriter {
    /// Hands the bytes over; fails when the hashing side has stopped listening.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.tx
            .send(Msg::Data(buf.to_vec()))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "hashing ended"))?;
        Ok(buf.len())
    }

    /// Nothing is buffered here.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Maps the failure of the RAR reader to the code the user can act on.
fn rar_error(err: ArchiveError) -> HashError {
    match err {
        ArchiveError::IoError(io) => return HashError::from_read(io),
        // The file is not a RAR at all (what its extension claims is wrong): damaged, like a
        // zip or a 7z that fails its signature.
        ArchiveError::RarError {
            code: "UNSUPPORTED_FORMAT",
            ..
        } => return HashError::Damaged,
        _ => {}
    }
    match err.failure() {
        ArchiveFailure::Password => HashError::Password,
        ArchiveFailure::Damaged => HashError::Damaged,
        _ => HashError::Unsupported,
    }
}

/// Decodes the set that starts at `first`, sending each file to `tx`. A file declared larger than
/// `max_entry_bytes` is announced but its bytes are dropped.
fn decode(first: &Path, tx: SyncSender<Msg>, max_entry_bytes: u64) -> Result<(), ArchiveError> {
    rar::stream(first, None, |member| {
        let gone = |_| io::Error::new(io::ErrorKind::BrokenPipe, "hashing ended");
        tx.send(Msg::Begin(member.clone())).map_err(gone)?;
        if member.size > max_entry_bytes {
            return Ok(None);
        }
        Ok(Some(Box::new(ChannelWriter { tx: tx.clone() })))
    })
}

/// The hashing side: what was hashed so far and the file in progress.
struct Hashing<'a> {
    /// The result being built.
    out: FileHashes,
    /// The file in progress, `None` between files and for a file left out.
    current: Option<Push>,
    /// The bounds.
    limits: &'a Limits,
}

impl Hashing<'_> {
    /// Closes the file in progress, if any.
    fn close(&mut self) {
        if let Some(push) = self.current.take() {
            self.out.entries.push(push.finish());
        }
    }

    /// Starts a file; says whether the archive holds more files than the limit allows.
    fn begin(&mut self, member: &Member) -> bool {
        self.close();
        if self.out.entries.len() >= self.limits.max_entries {
            self.out.truncated = true;
            return false;
        }
        if member.size > self.limits.max_entry_bytes {
            self.out.skipped += 1;
        } else {
            let max = self.limits.max_entry_bytes;
            self.current = Some(Push::new(&member.name, member.size, max));
        }
        true
    }

    /// Feeds bytes to the file in progress; a file that turns out too large is left out.
    fn data(&mut self, bytes: &[u8]) -> Result<(), HashError> {
        let Some(push) = &mut self.current else {
            return Ok(());
        };
        match push.push(bytes) {
            Err(HashError::TooLarge) => {
                self.current = None;
                self.out.skipped += 1;
                Ok(())
            }
            other => other,
        }
    }
}

/// Hashes what the decoding thread sends until it ends, the limit on entries is met or a stop
/// is asked. Returns whether it stopped early (the decoder then fails by design).
fn consume(
    rx: Receiver<Msg>,
    hashing: &mut Hashing<'_>,
    stop: &dyn Fn() -> bool,
) -> Result<bool, HashError> {
    for msg in rx {
        if stop() {
            return Err(HashError::Cancelled);
        }
        match msg {
            Msg::Begin(member) => {
                if !hashing.begin(&member) {
                    return Ok(true);
                }
            }
            Msg::Data(bytes) => hashing.data(&bytes)?,
        }
    }
    hashing.close();
    Ok(false)
}

/// Hashes the files of a RAR (`size` is the size of the first volume on disk). A file too large
/// is left out and counted; an encrypted or damaged archive fails as a whole.
pub(crate) fn hash_rar(
    path: &Path,
    size: u64,
    limits: &Limits,
    stop: &dyn Fn() -> bool,
) -> Result<FileHashes, HashError> {
    if size > limits.max_archive_bytes {
        return Err(HashError::TooLarge);
    }
    if !rar::is_first_volume(path) {
        return Err(HashError::Unsupported);
    }
    let (tx, rx) = sync_channel(zl_config::hashing::RAR_QUEUE_CHUNKS);
    let mut hashing = Hashing {
        out: FileHashes {
            container: Container::Rar,
            entries: Vec::new(),
            skipped: 0,
            truncated: false,
        },
        current: None,
        limits,
    };
    let max_entry = limits.max_entry_bytes;
    let (consumed, decoded) = std::thread::scope(|scope| {
        let job = scope.spawn(move || decode(path, tx, max_entry));
        // The receiver is gone when `consume` returns, which frees a decoder still writing.
        let consumed = consume(rx, &mut hashing, stop);
        (consumed, job.join())
    });
    let early = consumed?;
    match decoded {
        Ok(Err(err)) if !early => return Err(rar_error(err)),
        Err(_) => return Err(HashError::Unsupported),
        Ok(_) => {}
    }
    non_empty(hashing.out)
}
