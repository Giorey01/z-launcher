//! SHA-256 of a stream, counted and interruptible: the one place bytes are read for hashing.

use std::io::Read;

use ring::digest::{Context, SHA256};
use zl_config::backup::CHUNK_BYTES;

use crate::error::BackupError;
use crate::observe::{Observe, Phase, Progress};

/// Lower-case hex of `bytes`.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Where the bytes of a stream are counted: the phase, the running total and the observer.
pub struct Counter<'a> {
    /// The stage the bytes belong to.
    pub phase: Phase,
    /// Bytes counted so far, across every stream of the phase.
    pub done: u64,
    /// Bytes the phase will count, 0 when unknown.
    pub total: u64,
    /// Told the progress and asked whether to stop.
    pub observer: &'a dyn Observe,
}

impl Counter<'_> {
    /// Counts `n` more bytes, tells the observer and fails with `Cancelled` when asked to stop.
    pub fn add(&mut self, n: usize) -> Result<(), BackupError> {
        self.done += n as u64;
        self.observer.on_progress(Progress {
            phase: self.phase,
            done: self.done,
            total: self.total,
        });
        if self.observer.is_cancelled() {
            return Err(BackupError::Cancelled);
        }
        Ok(())
    }
}

/// Reads `reader` to its end in chunks, calling `sink` with each one; returns the byte count and
/// the SHA-256 of what was read. `limit` bounds the bytes read (a stream that has more is
/// `TooLarge`).
pub fn stream(
    reader: &mut dyn Read,
    counter: &mut Counter<'_>,
    limit: u64,
    sink: &mut dyn FnMut(&[u8]) -> Result<(), BackupError>,
) -> Result<(u64, String), BackupError> {
    let mut ctx = Context::new(&SHA256);
    let mut buf = vec![0u8; CHUNK_BYTES];
    let mut size = 0u64;
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        if size > limit {
            return Err(BackupError::TooLarge);
        }
        ctx.update(&buf[..n]);
        sink(&buf[..n])?;
        counter.add(n)?;
    }
    Ok((size, hex(ctx.finish().as_ref())))
}
