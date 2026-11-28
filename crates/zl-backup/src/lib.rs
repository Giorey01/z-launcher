//! Backup and restore of the whole configuration (RF-71): one ZIP with a manifest that lists
//! every file with its SHA-256, a consistent copy of the database, the themes, packs, user art
//! and jingles, and optionally the saves vault and the downloaded art. Restore verifies first,
//! migrates the database, moves the stored paths to the storage of the device and swaps the files
//! in so that a failure puts everything back. The contract is `docs/spec/backup.md`.
//!
//! The crate is synchronous and knows nothing of Android or of the application service: the
//! caller (`zl-core`) holds the live database, takes the safety backup between [`check`] and
//! [`prepare`], and closes and reopens its connection around [`commit`]. Secrets never enter a
//! backup.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

mod collect;
mod create;
mod digest;
mod error;
mod manifest;
pub mod names;
mod observe;
mod remap;
mod restore;
mod swap;
mod verify;

pub use create::{create, snapshot_database, CreateRequest};
pub use error::BackupError;
pub use manifest::{Entry, Group, Kind, Manifest, MANIFEST_NAME, VERSION};
pub use observe::{Observe, Observer, Phase, Progress, Silent};
pub use remap::{Mapped, Remapper};
pub use restore::{
    check, cleanup, commit, prepare, staging_dir, Prepared, RestoreReport, Unmapped, UnmappedKind,
};
pub use verify::{read_manifest, verify};
