//! PC games from an exe (`docs/spec/pc-games.md`): a folder with a Windows executable becomes a
//! game of the "PC" folder without hand work.
//!
//! The pipeline, in order: examine the folder and find the exe (`examine`, `pe`), choose the
//! client, put the folder where the client scans for games (`storage`), give the game its id for
//! the clients that have one (`client_id`), write the game file
//! `windows/<Title>.localgameid` and rescan (`add`). The result is always structured: the new
//! game's id or a [`PcError`] code the app translates. A storage folder inside `Android/data`
//! that only Shizuku can write is the one exception: the core answers with a plan
//! (`PcPlacement`) that the app carries out and `finish_pc_placement` completes. The settings of the pipeline (default
//! client, the storage folder of each client, copy instead of move) are in `settings`.

mod add;
mod client_id;
mod examine;
mod pe;
mod placement;
mod settings;
mod shortcut;
mod storage;

use std::path::PathBuf;

pub use add::{PcAddOutcome, PcGameRequest};
pub use examine::{examine_folder, title_of_folder, FolderExam, PcExecutable};
pub use pe::{Machine, PeInfo};
pub use placement::PcPlacement;
pub use settings::PcClient;

/// Why a PC game was not added. Each one has a stable code ([`PcError::code`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PcError {
    /// The folder has no executable besides installers and helpers.
    NoExecutable,
    /// Several executables could be the game: the user picks one of `candidates`.
    AmbiguousExecutable {
        /// The executables to choose from.
        candidates: Vec<PcExecutable>,
    },
    /// The executables of the folder (or the one given) are not Windows images.
    NotPe,
    /// No client was given and none is set as the default for non-Steam games.
    ClientMissing,
    /// The client is not known or has no way to import PC games.
    ClientUnsupported,
    /// The client needs a games storage folder and none is set.
    StorageNotSet,
    /// The client's games storage folder does not exist or cannot be written.
    StorageUnreachable,
    /// The folder could not be moved or copied into the storage folder.
    MoveFailed,
    /// The client runs games in a container and neither the request nor the settings name one.
    NoContainer,
    /// The game would not be under any drive of the client, so the client could not see it: the
    /// folder is outside them and there is no storage folder under a drive to move it to.
    OutsideDrives,
    /// The client gives games an id the user has to read in the client (GameHub Lite) and the
    /// request has none: nothing was placed. The user adds `exe` in the client, copies the id it
    /// shows and asks again with it.
    NeedsClientId {
        /// The exe the user has to pick in the client.
        exe: PathBuf,
    },
    /// The id of the client in the request is empty, has a blank in it or is too long.
    BadClientId,
    /// The same exe is already a game of the library.
    AlreadyAdded {
        /// The game that has it.
        game_id: i64,
    },
}

impl PcError {
    /// Stable snake_case code, shared with the fixtures and the apps.
    pub fn code(&self) -> &'static str {
        match self {
            PcError::NoExecutable => "no_executable",
            PcError::AmbiguousExecutable { .. } => "ambiguous_executable",
            PcError::NotPe => "not_pe",
            PcError::ClientMissing => "client_missing",
            PcError::ClientUnsupported => "client_unsupported",
            PcError::StorageNotSet => "storage_not_set",
            PcError::StorageUnreachable => "storage_unreachable",
            PcError::MoveFailed => "move_failed",
            PcError::NoContainer => "no_container",
            PcError::OutsideDrives => "outside_drives",
            PcError::NeedsClientId { .. } => "needs_client_id",
            PcError::BadClientId => "bad_client_id",
            PcError::AlreadyAdded { .. } => "already_added",
        }
    }
}
