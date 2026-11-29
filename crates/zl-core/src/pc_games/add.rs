//! The "add PC game" pipeline: from a folder to a game file in `windows/` and a rescan.

use std::fs;
use std::path::{Path, PathBuf};

use zl_config::pc_games::{GAME_FILE_EXTENSION, WINDOWS_FOLDER};
use zl_library::ScanProgress;
use zl_platforms::{
    PcImport, PcStrategy, PC_CLIENT_TAG, PC_CONTAINER_TAG, PC_EXE_TAG, PC_SHORTCUT_TAG,
};

use super::examine::{examine_folder, executable_at, title_of_folder, PcExecutable};
use super::shortcut::write_shortcut;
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
    /// The container the game runs in, for the clients that use one; the client's default of
    /// the settings when absent.
    pub container: Option<i64>,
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

/// What the pipeline knows once the client is chosen.
struct Target {
    /// The client's emulator id.
    client: String,
    /// How it takes games.
    strategy: PcStrategy,
    /// Its games storage folder, when the user set one (required by `scanned_folder`).
    storage: Option<PathBuf>,
    /// The container the game runs in, for the strategies that need one.
    container: Option<i64>,
}

/// The lines of the game file after `exe`: the client and, when it has them, its container and
/// shortcut.
struct Extras<'a> {
    /// The client (`pc_client`).
    client: &'a str,
    /// The container (`pc_container`).
    container: Option<i64>,
    /// The `.desktop` shortcut (`pc_shortcut`).
    shortcut: Option<&'a Path>,
}

/// The text of the game file: where the exe is, which client runs it and, when the client has
/// them, its container and shortcut.
fn game_file_text(exe: &Path, extras: &Extras<'_>) -> String {
    let mut text = format!(
        "[{PC_EXE_TAG}] {}\n[{PC_CLIENT_TAG}] {}\n",
        exe.to_string_lossy(),
        extras.client
    );
    if let Some(id) = extras.container {
        text.push_str(&format!("[{PC_CONTAINER_TAG}] {id}\n"));
    }
    if let Some(path) = extras.shortcut {
        text.push_str(&format!("[{PC_SHORTCUT_TAG}] {}\n", path.to_string_lossy()));
    }
    text
}

/// Where the exe will be once the folder is placed for a client that sees games through drives:
/// where it is when it already lies under a drive, else under the storage folder (which must lie
/// under a drive itself). `OutsideDrives` when neither is.
fn planned_exe_on_drives(
    import: &PcImport,
    target: &Target,
    folder: &Path,
    exe: &PcExecutable,
) -> Result<PathBuf, PcError> {
    if import.windows_path(&exe.path.to_string_lossy()).is_some() {
        return Ok(exe.path.clone());
    }
    let storage = target.storage.as_ref().ok_or(PcError::OutsideDrives)?;
    let planned = planned_folder(folder, storage).join(&exe.relative);
    import
        .windows_path(&planned.to_string_lossy())
        .ok_or(PcError::OutsideDrives)?;
    Ok(planned)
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

    /// The client of a request and what its strategy needs: `ClientMissing` and
    /// `ClientUnsupported` for no or an unknown client, `StorageNotSet` for a scanned folder
    /// that was not set, `NoContainer` for a container client with none given or set.
    fn pc_client_target(&self, request: &PcGameRequest) -> Result<Target, Failure> {
        let client = match request.client.as_deref().filter(|c| !c.is_empty()) {
            Some(c) => c.to_string(),
            None => self.pc_default_client()?.ok_or(PcError::ClientMissing)?,
        };
        let strategy = self
            .pc_import_of(&client)
            .ok_or(PcError::ClientUnsupported)?
            .strategy;
        let storage = self.pc_storage(&client)?.map(PathBuf::from);
        if strategy == PcStrategy::ScannedFolder && storage.is_none() {
            return Err(PcError::StorageNotSet.into());
        }
        let container = if strategy.needs_container() {
            let given = match request.container {
                Some(n) if n < 0 => return Err(CoreError::InvalidInput.into()),
                Some(n) => Some(n),
                None => self.pc_container(&client)?,
            };
            Some(given.ok_or(PcError::NoContainer)?)
        } else {
            None
        };
        Ok(Target {
            client,
            strategy,
            storage,
            container,
        })
    }

    /// The `pc_import` of an emulator, when it has one.
    pub(super) fn pc_import_of(&self, client: &str) -> Option<&PcImport> {
        self.platforms.emulator(client)?.pc_import.as_ref()
    }

    /// Where the exe will be after the folder is placed, refusing (before anything moves) a
    /// game the client could not see.
    fn planned_exe(
        &self,
        target: &Target,
        folder: &Path,
        exe: &PcExecutable,
    ) -> Result<PathBuf, PcError> {
        match (target.strategy, &target.storage) {
            (PcStrategy::ScannedFolder, Some(storage)) => {
                Ok(planned_folder(folder, storage).join(&exe.relative))
            }
            (PcStrategy::ScannedFolder, None) => Err(PcError::StorageNotSet),
            _ => {
                let import = self
                    .pc_import_of(&target.client)
                    .ok_or(PcError::ClientUnsupported)?;
                planned_exe_on_drives(import, target, folder, exe)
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

    /// The pipeline: examine, choose the client, refuse a duplicate or a game the client cannot
    /// see, place the folder, write the shortcut when the client needs one, write the game file,
    /// rescan.
    fn add_pc_game_inner(
        &self,
        request: &PcGameRequest,
        progress: &dyn ScanProgress,
    ) -> Result<i64, Failure> {
        let folder = PathBuf::from(&request.folder);
        if !folder.is_dir() {
            return Err(CoreError::InvalidInput.into());
        }
        let target = self.pc_client_target(request)?;
        let exe = choose_exe(&folder, request.exe.as_deref())?;
        let title = match request.title.as_deref().map(str::trim) {
            Some(t) if !t.is_empty() => t.to_string(),
            _ => title_of_folder(&folder),
        };
        let stem = file_stem(&title).ok_or(CoreError::InvalidInput)?;
        let root = self.roots()?.into_iter().find(|r| r.enabled);
        let root = PathBuf::from(root.ok_or(CoreError::NotFound)?.path);
        let planned = self.planned_exe(&target, &folder, &exe)?;
        for known in [&exe.path, &planned] {
            if let Some(game_id) = self.pc_game_with_exe(known)? {
                return Err(PcError::AlreadyAdded { game_id }.into());
            }
        }
        let placed = self.place_game(&target, &folder, &exe, &planned)?;
        let shortcut = self.write_pc_shortcut(&target, &stem, &title, &placed)?;
        let extras = Extras {
            client: &target.client,
            container: target.container,
            shortcut: shortcut.as_deref(),
        };
        self.write_game_file(&root, &stem, &placed, &extras, progress)
    }

    /// Puts the folder where the client finds it (nothing to do when the exe is already at its
    /// planned place) and returns the exe's final path.
    fn place_game(
        &self,
        target: &Target,
        folder: &Path,
        exe: &PcExecutable,
        planned: &Path,
    ) -> Result<PathBuf, Failure> {
        let must_place = target.strategy == PcStrategy::ScannedFolder || planned != exe.path;
        let Some(storage) = target.storage.as_ref().filter(|_| must_place) else {
            return Ok(exe.path.clone());
        };
        let copy = self.pc_copy_instead_of_move()?;
        Ok(place_in_storage(folder, storage, copy)?.join(&exe.relative))
    }

    /// The `.desktop` shortcut of the exe at `exe`, for the `desktop_shortcut` strategy; `None`
    /// for the others. `OutsideDrives` if the path somehow does not map.
    fn write_pc_shortcut(
        &self,
        target: &Target,
        stem: &str,
        title: &str,
        exe: &Path,
    ) -> Result<Option<PathBuf>, Failure> {
        if target.strategy != PcStrategy::DesktopShortcut {
            return Ok(None);
        }
        let import = self
            .pc_import_of(&target.client)
            .ok_or(PcError::ClientUnsupported)?;
        let win_path = import
            .windows_path(&exe.to_string_lossy())
            .ok_or(PcError::OutsideDrives)?;
        let container = target.container.ok_or(PcError::NoContainer)?;
        Ok(Some(write_shortcut(
            import, stem, title, &win_path, container,
        )?))
    }

    /// Writes `windows/<stem>.localgameid` in the first games folder, rescans and returns the
    /// game's id.
    fn write_game_file(
        &self,
        root: &Path,
        stem: &str,
        exe: &Path,
        extras: &Extras<'_>,
        progress: &dyn ScanProgress,
    ) -> Result<i64, Failure> {
        let dir = self.console_dir(root, WINDOWS_FOLDER);
        fs::create_dir_all(&dir).map_err(|_| CoreError::Io)?;
        let text = game_file_text(exe, extras);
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
