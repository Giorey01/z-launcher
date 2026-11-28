//! What a backup or a restore tells the app while it works: structured progress events and a
//! question, "should I stop?". Never sentences.

use std::sync::Arc;

/// The stage of the work, in the order a restore goes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Copying the database.
    Database,
    /// Writing the files into the archive.
    Files,
    /// Checking every entry of an archive against the manifest.
    Verify,
    /// The safety backup of the current state.
    Safety,
    /// Unpacking the archive into the working folder.
    Extract,
    /// Migrating the database and rewriting the paths.
    Remap,
    /// Replacing the live files.
    Swap,
}

/// How far a phase has got: bytes done of bytes total (`total` 0 when unknown).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// The stage.
    pub phase: Phase,
    /// Bytes processed so far in this phase.
    pub done: u64,
    /// Bytes this phase will process, 0 when not known.
    pub total: u64,
}

/// Told how the work goes, implemented by the caller; it can stop the work.
pub trait Observe: Send + Sync {
    /// A step of the work. Called at most about once per chunk and at the end of a phase.
    fn on_progress(&self, progress: Progress);
    /// Whether the user asked to stop.
    fn is_cancelled(&self) -> bool;
}

/// The observer shared with the extraction threads.
pub type Observer = Arc<dyn Observe>;

/// An observer that ignores everything and never stops (callers with no UI).
pub struct Silent;

impl Observe for Silent {
    /// Nothing to tell.
    fn on_progress(&self, _progress: Progress) {}

    /// Never stops.
    fn is_cancelled(&self) -> bool {
        false
    }
}
