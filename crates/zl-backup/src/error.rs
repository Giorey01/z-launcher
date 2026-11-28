//! Structured errors: stable codes the apps translate, never sentences.

use std::io;

use thiserror::Error;
use zl_archive::{ArchiveError, ArchiveFailure};
use zl_db::DbError;

/// Why a backup or a restore failed. [`BackupError::code`] is the stable spelling.
#[derive(Debug, Error)]
pub enum BackupError {
    /// The archive file does not exist.
    #[error("not_found")]
    NotFound,
    /// The file is not a backup this app knows (no manifest, wrong format, unreadable).
    #[error("not_a_backup")]
    NotABackup,
    /// The backup was written by a newer format than this app reads.
    #[error("newer_format {found}")]
    NewerFormat {
        /// The `version` found in the manifest.
        found: u32,
    },
    /// An entry is missing, extra, of another size or of another SHA-256.
    #[error("damaged {entry}")]
    Damaged {
        /// The entry's path inside the archive.
        entry: String,
    },
    /// A path in the manifest or the archive leaves its folder or is malformed.
    #[error("unsafe_entry {entry}")]
    UnsafeEntry {
        /// The entry's path.
        entry: String,
    },
    /// The archive declares or expands to more than the limits allow.
    #[error("too_large")]
    TooLarge,
    /// The database in the backup is from a newer app than this one.
    #[error("newer_database")]
    NewerDatabase,
    /// The disk is full.
    #[error("no_space")]
    NoSpace,
    /// The caller asked to stop.
    #[error("cancelled")]
    Cancelled,
    /// A file operation failed.
    #[error("io: {0}")]
    Io(#[source] io::Error),
    /// The database failed.
    #[error("database: {0}")]
    Database(#[source] DbError),
}

impl BackupError {
    /// The stable code of the error, lower case, as the spec lists it.
    pub fn code(&self) -> &'static str {
        match self {
            BackupError::NotFound => "not_found",
            BackupError::NotABackup => "not_a_backup",
            BackupError::NewerFormat { .. } => "newer_format",
            BackupError::Damaged { .. } => "damaged",
            BackupError::UnsafeEntry { .. } => "unsafe_entry",
            BackupError::TooLarge => "too_large",
            BackupError::NewerDatabase => "newer_database",
            BackupError::NoSpace => "no_space",
            BackupError::Cancelled => "cancelled",
            BackupError::Io(_) => "io",
            BackupError::Database(_) => "database",
        }
    }

    /// What the error is about (an entry path), empty when it is about nothing in particular.
    pub fn subject(&self) -> &str {
        match self {
            BackupError::Damaged { entry } | BackupError::UnsafeEntry { entry } => entry,
            _ => "",
        }
    }
}

impl From<io::Error> for BackupError {
    /// A full disk keeps its own code; a stop request raised inside a reader is a stop.
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::StorageFull => BackupError::NoSpace,
            io::ErrorKind::NotFound => BackupError::NotFound,
            _ => BackupError::Io(e),
        }
    }
}

impl From<DbError> for BackupError {
    /// A database from a newer app is its own code.
    fn from(e: DbError) -> Self {
        match e {
            DbError::NewerSchema { .. } => BackupError::NewerDatabase,
            other => BackupError::Database(other),
        }
    }
}

impl From<zip::result::ZipError> for BackupError {
    /// A ZIP that cannot be read is not a backup.
    fn from(e: zip::result::ZipError) -> Self {
        match e {
            zip::result::ZipError::Io(io) => io.into(),
            _ => BackupError::NotABackup,
        }
    }
}

impl From<ArchiveError> for BackupError {
    /// The extraction's failure, with the unsafe entry and the stop kept apart.
    fn from(e: ArchiveError) -> Self {
        match e {
            ArchiveError::Cancelled => BackupError::Cancelled,
            ArchiveError::SecurityError(entry) => BackupError::UnsafeEntry { entry },
            ArchiveError::NotFound(_) => BackupError::NotFound,
            other => match other.failure() {
                ArchiveFailure::NoSpace => BackupError::NoSpace,
                ArchiveFailure::Damaged => BackupError::Damaged {
                    entry: String::new(),
                },
                _ => BackupError::Io(io::Error::other(other.to_string())),
            },
        }
    }
}
