//! The "add PC game" pipeline: from a folder to a game file in `windows/` and a rescan.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::pc_games::{GAME_FILE_EXTENSION, WINDOWS_FOLDER};
use zl_library::ScanProgress;
use zl_platforms::{PcStrategy, PC_CLIENT_TAG, PC_EXE_TAG};

use super::examine::{examine_folder, executable_at, title_of_folder, PcExecutable};
use super::storage::{place_in_storage, planned_folder};
use super::PcError;
use crate::app_games::{file_stem, free_path};
use crate::error::CoreError;
use crate::Service;

/// What to add.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PcGameRequest {
    /// The game folder (absolute path).
    pub folder: String,
    /// The exe to run, when the user (or a Pod) already chose it: a path inside `folder`. It
    /// is used even if its name looks like an installer.
    pub exe: Option<String>,
    /// The title; the cleaned folder name when absent or blank.
    pub title: Option<String>,
    /// The client; the default client of the settings when absent.
    pub client: Option<String>,
}

/// The result of adding a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PcAddOutcome {
    /// The game is in the library.
    Added {
        /// Its id.
        game_id: i64,
    },
    /// Nothing was added; the code says why (and, for an ambiguous folder, what to choose from).
    Refused {
        /// The reason.
        error: PcError,
    },
}

/// A failure inside the pipeline: a refusal the user can act on, or a failure of the core.
enum Failure {
    /// A coded refusal.
    Refused(PcError),
    /// Something broke (database, file system).
    Core(CoreError),
}

impl From<PcError> for Failure {
    /// A refusal.
    fn from(e: PcError) -> Self {
        Failure::Refused(e)
    }
}

impl From<CoreError> for Failure {
    /// A failure of the core.
    fn from(e: CoreError) -> Self {
        Failure::Core(e)
    }
}

/// The exe to run: the one given (it must lie inside `folder` and be a Windows image), or the
/// only candidate of the folder, or the ambiguity.
fn choose_exe(folder: &Path, wanted: Option<&str>) -> Result<PcExecutable, Failure> {
    if let Some(wanted) = wanted {
        let path = PathBuf::from(wanted);
        if !path.starts_with(folder) {
            return Err(CoreError::InvalidInput.into());
        }
        return Ok(executable_at(folder, &path).ok_or(PcError::NotPe)?);
    }
    let mut found = examine_folder(folder)?.executables;
    if found.len() == 1 {
        return Ok(found.remove(0));
    }
    Err(PcError::AmbiguousExecutable { candidates: found }.into())
}

/// The text of the game file: where the exe is and which client runs it.
fn game_file_text(exe: &Path, client: &str) -> String {
    format!(
        "[{PC_EXE_TAG}] {}\n[{PC_CLIENT_TAG}] {client}\n",
        exe.to_string_lossy()
    )
}

impl Service {
    /// Adds a PC game from a folder (see the module docs of `pc_games`). A refusal comes back
    /// as [`PcAddOutcome::Refused`] with its code; `CoreError` is for what broke (database,
    /// writing the game file), `InvalidInput` for a folder that is not one, an exe outside it
    /// or a title with no usable character, `NotFound` when no games folder is enabled.
    pub fn add_pc_game(
        &self,
        request: &PcGameRequest,
        progress: &dyn ScanProgress,
    ) -> Result<PcAddOutcome, CoreError> {
        match self.add_pc_game_inner(request, progress) {
            Ok(game_id) => Ok(PcAddOutcome::Added { game_id }),
            Err(Failure::Refused(error)) => Ok(PcAddOutcome::Refused { error }),
            Err(Failure::Core(e)) => Err(e),
        }
    }

    /// The client of a request and the folder where it scans for games: the strategy decides
    /// what is needed. `ClientMissing`, `ClientUnsupported` and `StorageNotSet` otherwise.
    fn pc_client_target(&self, request: &PcGameRequest) -> Result<(String, PathBuf), Failure> {
        let client = match request.client.as_deref().filter(|c| !c.is_empty()) {
            Some(c) => c.to_string(),
            None => self.pc_default_client()?.ok_or(PcError::ClientMissing)?,
        };
        let import = self
            .platforms
            .emulator(&client)
            .and_then(|e| e.pc_import.as_ref())
            .ok_or(PcError::ClientUnsupported)?;
        match import.strategy {
            PcStrategy::ScannedFolder => {
                let storage = self.pc_storage(&client)?.ok_or(PcError::StorageNotSet)?;
                Ok((client, PathBuf::from(storage)))
            }
        }
    }

    /// The game already in the library that runs `exe`, if any.
    fn pc_game_with_exe(&self, exe: &Path) -> Result<Option<i64>, CoreError> {
        let wanted = exe.to_string_lossy();
        let games = self.listed_games(Some(WINDOWS_FOLDER))?;
        let db = self.db();
        for game in games {
            let tags = db.game_tags(game.id)?;
            if tags
                .iter()
                .any(|(k, v)| k == PC_EXE_TAG && v.trim() == wanted)
            {
                return Ok(Some(game.id));
            }
        }
        Ok(None)
    }

    /// The pipeline: examine, choose the client, refuse a duplicate, place the folder, write
    /// the game file, rescan.
    fn add_pc_game_inner(
        &self,
        request: &PcGameRequest,
        progress: &dyn ScanProgress,
    ) -> Result<i64, Failure> {
        let folder = PathBuf::from(&request.folder);
        if !folder.is_dir() {
            return Err(CoreError::InvalidInput.into());
        }
        let (client, storage) = self.pc_client_target(request)?;
        let exe = choose_exe(&folder, request.exe.as_deref())?;
        let title = match request.title.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => t.to_string(),
            _ => title_of_folder(&folder),
        };
        let stem = file_stem(&title).ok_or(CoreError::InvalidInput)?;
        let root = self.roots()?.into_iter().find(|r| r.enabled);
        let root = PathBuf::from(root.ok_or(CoreError::NotFound)?.path);
        let planned = planned_folder(&folder, &storage).join(&exe.relative);
        for known in [&exe.path, &planned] {
            if let Some(game_id) = self.pc_game_with_exe(known)? {
                return Err(PcError::AlreadyAdded { game_id }.into());
            }
        }
        let copy = self.pc_copy_instead_of_move()?;
        let placed = place_in_storage(&folder, &storage, copy)?.join(&exe.relative);
        self.write_game_file(&root, &stem, &placed, &client, progress)
    }

    /// Writes `windows/<stem>.localgameid` in the first games folder, rescans and returns the
    /// game's id.
    fn write_game_file(
        &self,
        root: &Path,
        stem: &str,
        exe: &Path,
        client: &str,
        progress: &dyn ScanProgress,
    ) -> Result<i64, Failure> {
        let dir = self.console_dir(root, WINDOWS_FOLDER);
        fs::create_dir_all(&dir).map_err(|_| CoreError::Io)?;
        let text = game_file_text(exe, client);
        let path = free_path(&dir, stem, GAME_FILE_EXTENSION, &text);
        fs::write(&path, text).map_err(|_| CoreError::Io)?;
        self.scan(progress)?;
        let game = self
            .db()
            .game_by_path(&path.to_string_lossy())
            .map_err(CoreError::from)?;
        Ok(game.ok_or(CoreError::NotFound)?.id)
    }
}
