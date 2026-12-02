//! The error the apps see: a code (and the subject it is about), never a sentence.

use zl_core::CoreError as ServiceError;

/// Failure of a core call. Kotlin receives it as `CoreException`; the app maps each variant to
/// a translated message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    /// The library database failed.
    #[error("database")]
    Database,
    /// The database was written by a newer app.
    #[error("database_too_new")]
    DatabaseTooNew,
    /// The platform and emulator data could not be loaded.
    #[error("data {code}")]
    Data {
        /// Stable code of the problem.
        code: String,
    },
    /// A launch could not be planned.
    #[error("launch {code} {detail}")]
    Launch {
        /// Stable code (`unknown_platform`, `missing_variable`, ...).
        code: String,
        /// What the code is about, possibly empty.
        detail: String,
    },
    /// The game, root or platform does not exist.
    #[error("not_found")]
    NotFound,
    /// An argument is not usable.
    #[error("invalid_input")]
    InvalidInput,
    /// A theme file or archive could not be imported; `code` is `zip`, `io`, `no_theme`,
    /// `unsafe_path`, `symlink`, `too_many_entries`, `too_large`, `compression_ratio` or
    /// `missing_manifest`.
    #[error("theme {code}")]
    Theme {
        /// Stable code of the problem.
        code: String,
    },
    /// The dock has no free slot.
    #[error("dock_full")]
    DockFull,
    /// An I/O error occurred.
    #[error("io")]
    Io,
    /// The saves vault failed; `code` is the code of `docs/spec/saves.md` (`SHIZUKU_NOT_RUNNING`,
    /// `BLOB_CORRUPT`, `NOT_A_SAVES_ZIP`...).
    #[error("saves {code}")]
    Saves {
        /// Stable code of the problem.
        code: String,
    },
    /// A backup or a restore failed; `code` is the code of `docs/spec/backup.md`.
    #[error("backup {code} {subject}")]
    Backup {
        /// Stable code of the problem (`damaged`, `newer_format`, `busy`...).
        code: String,
        /// What the code is about, possibly empty.
        subject: String,
    },
    /// A Pod operation failed.
    #[error("pod {issues:?}")]
    Pod {
        /// Issue codes.
        issues: Vec<String>,
    },
}

impl From<ServiceError> for CoreError {
    /// One to one.
    fn from(e: ServiceError) -> Self {
        match e {
            ServiceError::Database => CoreError::Database,
            ServiceError::DatabaseTooNew => CoreError::DatabaseTooNew,
            ServiceError::Data { code } => CoreError::Data { code },
            ServiceError::Launch { code, detail } => CoreError::Launch { code, detail },
            ServiceError::NotFound => CoreError::NotFound,
            ServiceError::InvalidInput => CoreError::InvalidInput,
            ServiceError::Theme { code } => CoreError::Theme { code },
            ServiceError::DockFull => CoreError::DockFull,
            ServiceError::Io => CoreError::Io,
            ServiceError::Saves { code } => CoreError::Saves { code },
            ServiceError::Backup { code, subject } => CoreError::Backup { code, subject },
            ServiceError::Pod { issues } => CoreError::Pod { issues },
            // Carried as `Data` with a `perf_` prefix so the app's exhaustive error handling keeps
            // compiling; it can be promoted to a variant of its own with the Kotlin side.
            ServiceError::Perf { code } => CoreError::Data {
                code: format!("perf_{code}"),
            },
        }
    }
}
