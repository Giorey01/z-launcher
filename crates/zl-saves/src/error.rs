//! Structured errors: stable codes the apps translate, never sentences.

use thiserror::Error;

use crate::access::{AccessError, Reach};

/// Why an operation of the vault failed. [`SaveError::code`] is the stable spelling.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SaveError {
    /// The folder of the emulator cannot be read: the reason is the reach code.
    #[error("unreachable {0:?}")]
    Unreachable(Reach),
    /// The location does not exist for this emulator.
    #[error("no_such_location")]
    NoSuchLocation,
    /// The location needs an id the game does not have.
    #[error("no_game_key")]
    NoGameKey,
    /// The scope holds too many files or bytes.
    #[error("too_large")]
    TooLarge,
    /// A blob a snapshot needs is not in the store.
    #[error("blob_missing")]
    BlobMissing,
    /// A blob does not hash to its name.
    #[error("blob_corrupt")]
    BlobCorrupt,
    /// The copy of the current state before a restore failed.
    #[error("safety_failed")]
    SafetyFailed,
    /// A file could not be written to the emulator's folder.
    #[error("write_failed")]
    WriteFailed,
    /// A file written does not read back with the expected SHA-256.
    #[error("verify_failed")]
    VerifyFailed,
    /// A file of the emulator could not be read.
    #[error("read_failed")]
    ReadFailed,
    /// A path of an imported file leaves its folder or is malformed.
    #[error("unsafe_path")]
    UnsafePath,
    /// The ZIP is not one this vault wrote.
    #[error("not_a_saves_zip")]
    NotASavesZip,
    /// The import is bigger than the limits allow.
    #[error("import_too_large")]
    ImportTooLarge,
    /// A file of an import does not hash to what the manifest says.
    #[error("hash_mismatch")]
    HashMismatch,
    /// A file of the vault's own store failed.
    #[error("io")]
    Io,
}

impl SaveError {
    /// The stable code of the error, upper case, as the spec lists it.
    pub fn code(&self) -> &'static str {
        match self {
            SaveError::Unreachable(_) => "UNREACHABLE",
            SaveError::NoSuchLocation => "NO_SUCH_LOCATION",
            SaveError::NoGameKey => "NO_GAME_KEY",
            SaveError::TooLarge => "TOO_LARGE",
            SaveError::BlobMissing => "BLOB_MISSING",
            SaveError::BlobCorrupt => "BLOB_CORRUPT",
            SaveError::SafetyFailed => "SAFETY_FAILED",
            SaveError::WriteFailed => "WRITE_FAILED",
            SaveError::VerifyFailed => "VERIFY_FAILED",
            SaveError::ReadFailed => "READ_FAILED",
            SaveError::UnsafePath => "UNSAFE_PATH",
            SaveError::NotASavesZip => "NOT_A_SAVES_ZIP",
            SaveError::ImportTooLarge => "IMPORT_TOO_LARGE",
            SaveError::HashMismatch => "HASH_MISMATCH",
            SaveError::Io => "IO",
        }
    }
}

impl From<std::io::Error> for SaveError {
    /// A failure of the vault's own files.
    fn from(_: std::io::Error) -> Self {
        SaveError::Io
    }
}

impl From<AccessError> for SaveError {
    /// A failure reading the emulator's files.
    fn from(_: AccessError) -> Self {
        SaveError::ReadFailed
    }
}
