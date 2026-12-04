//! The save files of the emulators (RF-33, RF-57..60, RF-81): where they are (location data of
//! `emulators.json`), what the app can reach (the [`FileAccess`] trait Kotlin implements),
//! versioned snapshots named by SHA-256, safe restore and import and export. The meaning of every
//! rule is in `docs/spec/saves.md`.
//!
//! The crate is synchronous and knows nothing of the library database or of Android: it takes a
//! [`FileAccess`], a [`BlobStore`] and the platform data, and returns records. `zl-core` keeps
//! the records in the database and decides when to take a snapshot.
#![warn(
    missing_docs,
    clippy::missing_docs_in_private_items,
    clippy::too_many_lines,
    clippy::cognitive_complexity
)]

mod access;
mod blobs;
mod cached;
mod discover;
mod error;
mod found_bases;
mod gather;
mod locate;
mod pattern;
mod presence;
mod restore;
pub mod retention;
mod snapshot;
mod transfer;

pub use access::{AccessError, AccessState, Entry, FileAccess, LocalFs, Reach, ShizukuState, Tier};
pub use blobs::{is_sha256, sha256_of, BlobStore, Ingested};
pub use error::SaveError;
pub use found_bases::FoundBases;
pub use gather::{
    emulator_reports, game_scopes, shared_scopes, EmulatorReport, Env, Gathered, Unit,
};
pub use locate::{applies_to, location_root, pick_base, BaseEnv, BaseOutcome, Found};
pub use pattern::{GameKey, Pattern};
pub use presence::{presence, GamePresence, Presence};
pub use restore::{restore, verify_blobs, Restore};
pub use snapshot::{capture, digest_of, Capture, FileRecord, Reason};
pub use transfer::{
    export_raw, export_zip, import_raw, import_zip, safe_rel, Imported, Manifest, ManifestFile,
    MANIFEST_NAME,
};
