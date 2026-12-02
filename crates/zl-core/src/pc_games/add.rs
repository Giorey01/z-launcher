//! The "add PC game" pipeline: from a folder to a game file in `windows/` and a rescan.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use zl_config::pc_games::{GAME_FILE_EXTENSION, WINDOWS_FOLDER};
use zl_library::ScanProgress;
use zl_platforms::{
    PcImport, PcStrategy, ANDROID_PACKAGE_TAG, PC_CLIENT_TAG, PC_CONTAINER_TAG, PC_EXE_REL_TAG,
    PC_EXE_TAG, PC_SHORTCUT_TAG,
};

use super::client_id::{ensure_app_id, validate_client_id};
use super::examine::{examine_folder, executable_at, title_of_folder, PcExecutable};
use super::placement::PcPlacement;
use super::shortcut::write_shortcut;
use super::storage::{needs_privileged, place_in_storage, planned_folder};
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
    /// The id the client gave the game, for the clients whose ids the user reads in the client
    /// (`manual_id`: GameHub Lite). Without it such a client is refused with `needs_client_id`;
    /// the other clients ignore it.
    pub client_id: Option<String>,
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
    /// The client's storage folder is inside `Android/data` and the core cannot write there:
    /// nothing was moved or written. The app places the folder with its privileged service and
    /// calls [`Service::finish_pc_placement`] with this plan (`docs/spec/pc-games.md` §3.6).
    NeedsPlacement {
        /// What to place and where.
        placement: PcPlacement,
    },
}

/// A failure inside the pipeline: a refusal the user can act on, a plan only the app can carry
/// out, or a failure of the core.
pub(super) enum Failure {
    /// A coded refusal.
    Refused(PcError),
    /// The folder has to be placed by the app (a restricted storage folder).
    Placement(Box<PcPlacement>),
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

/// The lines of the game file besides `exe`: the client's id of the game before it, the client
/// and, when it has them, its container, shortcut and the exe to run after it.
pub(super) struct Extras<'a> {
    /// The id the client knows the game by (`localgameid`).
    pub(super) game_id: Option<&'a str>,
    /// The client (`pc_client`).
    pub(super) client: &'a str,
    /// The exe relative to the game folder (`pc_exe_rel`), when the client must be told which
    /// one of several to run.
    pub(super) exe_rel: Option<&'a str>,
    /// The container (`pc_container`).
    pub(super) container: Option<i64>,
    /// The `.desktop` shortcut (`pc_shortcut`).
    pub(super) shortcut: Option<&'a Path>,
}

/// The text of the game file: the client's id of the game (when it has one), where the exe is,
/// which client runs it and, when the client has them, its container, shortcut and exe to run.
fn game_file_text(exe: &Path, extras: &Extras<'_>) -> String {
    let mut text = String::new();
    if let Some(id) = extras.game_id {
        text.push_str(&format!("[{ANDROID_PACKAGE_TAG}] {id}\n"));
    }
    text.push_str(&format!(
        "[{PC_EXE_TAG}] {}\n[{PC_CLIENT_TAG}] {}\n",
        exe.to_string_lossy(),
        extras.client
    ));
    if let Some(relative) = extras.exe_rel {
        text.push_str(&format!("[{PC_EXE_REL_TAG}] {relative}\n"));
    }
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

/// The plan the app carries out for a storage folder only Shizuku can write: the folder goes to
/// `<storage>/<its name>`. Clients that need more than the folder (an id file, a shortcut) are
/// refused with `storage_unreachable` instead.
fn privileged_plan(
    target: &Target,
    folder: &Path,
    exe: &PcExecutable,
    title: &str,
    copy_instead: bool,
) -> Failure {
    let (Some(storage), Some(name)) = (target.storage.as_ref(), folder.file_name()) else {
        return PcError::MoveFailed.into();
    };
    if target.strategy != PcStrategy::ScannedFolder {
        return PcError::StorageUnreachable.into();
    }
    Failure::Placement(Box::new(PcPlacement {
        client: target.client.clone(),
        title: title.to_string(),
        source: folder.to_path_buf(),
        target: storage.join(name),
        exe_relative: exe.relative.clone(),
        copy_instead,
    }))
}

/// The id of the client the user read in it, for `manual_id` clients (`None` for the others):
/// `NeedsClientId` (with the exe to pick in the client) when the request has none, `BadClientId`
/// when it is not an id.
fn manual_client_id(
    target: &Target,
    request: &PcGameRequest,
    exe: &PcExecutable,
) -> Result<Option<String>, PcError> {
    if target.strategy != PcStrategy::ManualId {
        return Ok(None);
    }
    match request.client_id.as_deref() {
        None => Err(PcError::NeedsClientId {
            exe: exe.path.clone(),
        }),
        Some(text) => validate_client_id(text).map(Some),
    }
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
            Err(Failure::Placement(placement)) => Ok(PcAddOutcome::NeedsPlacement {
                placement: *placement,
            }),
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
        let storage = match strategy {
            PcStrategy::ManualId => None,
            _ => self.pc_storage(&client)?.map(PathBuf::from),
        };
        if strategy.uses_storage_folder() && storage.is_none() {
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
            (s, Some(storage)) if s.uses_storage_folder() => {
                Ok(planned_folder(folder, storage).join(&exe.relative))
            }
            (s, None) if s.uses_storage_folder() => Err(PcError::StorageNotSet),
            (PcStrategy::ManualId, _) => Ok(exe.path.clone()),
            _ => {
                let import = self
                    .pc_import_of(&target.client)
                    .ok_or(PcError::ClientUnsupported)?;
                planned_exe_on_drives(import, target, folder, exe)
            }
        }
    }

    /// The game already in the library that runs `exe`, if any.
    pub(super) fn pc_game_with_exe(&self, exe: &Path) -> Result<Option<i64>, CoreError> {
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
        let mut game_id = manual_client_id(&target, request, &exe)?;
        let exe_rel = self.exe_to_tell(&target, &exe);
        let placed = self.place_game(&target, &folder, &exe, &planned, &title)?;
        if target.strategy == PcStrategy::ScannedFolderWithId {
            game_id = Some(self.assign_app_id(&target, &folder)?);
        }
        let shortcut = self.write_pc_shortcut(&target, &stem, &title, &placed)?;
        let extras = Extras {
            game_id: game_id.as_deref(),
            client: &target.client,
            exe_rel: exe_rel.as_deref(),
            container: target.container,
            shortcut: shortcut.as_deref(),
        };
        self.write_game_file(&root, &stem, &placed, &extras, progress)
    }

    /// The path of `exe` inside the game folder, for the client that has to be told which exe to
    /// run: always for `scanned_folder_with_id`. GameNative's own filter drops fewer executables
    /// than ours (only `unins*`), so a folder with one exe for us may hold several for it.
    fn exe_to_tell(&self, target: &Target, exe: &PcExecutable) -> Option<String> {
        (target.strategy == PcStrategy::ScannedFolderWithId).then(|| exe.relative.clone())
    }

    /// The id GameNative knows the game in `folder` (already placed in the storage folder) by:
    /// the one of its `.gamenative`, else a new one that no other folder of the storage folder
    /// and no other GameNative game of the library has, written to the file.
    fn assign_app_id(&self, target: &Target, folder: &Path) -> Result<String, Failure> {
        let storage = target.storage.as_ref().ok_or(PcError::StorageNotSet)?;
        let taken = self.pc_client_ids(&target.client)?;
        let id = ensure_app_id(&planned_folder(folder, storage), storage, &taken)?;
        Ok(id.to_string())
    }

    /// The ids (`localgameid`) of the games of the library that run in `client`.
    fn pc_client_ids(&self, client: &str) -> Result<HashSet<i32>, CoreError> {
        let games = self.listed_games(Some(WINDOWS_FOLDER))?;
        let db = self.db();
        let mut ids = HashSet::new();
        for game in games {
            let tags = db.game_tags(game.id)?;
            let of_client = tags
                .iter()
                .any(|(k, v)| k == PC_CLIENT_TAG && v.trim() == client);
            let id = tags.iter().find(|(k, _)| k == ANDROID_PACKAGE_TAG);
            if let (true, Some((_, id))) = (of_client, id) {
                ids.extend(id.trim().parse::<i32>().ok());
            }
        }
        Ok(ids)
    }

    /// Puts the folder where the client finds it (nothing to do when the exe is already at its
    /// planned place) and returns the exe's final path.
    ///
    /// A storage folder only Shizuku can write becomes a [`Failure::Placement`] for the app
    /// (`ScannedFolder` clients only: the others need files written next to the game).
    fn place_game(
        &self,
        target: &Target,
        folder: &Path,
        exe: &PcExecutable,
        planned: &Path,
        title: &str,
    ) -> Result<PathBuf, Failure> {
        let must_place = target.strategy.uses_storage_folder() || planned != exe.path;
        let Some(storage) = target.storage.as_ref().filter(|_| must_place) else {
            return Ok(exe.path.clone());
        };
        let copy = self.pc_copy_instead_of_move()?;
        if needs_privileged(storage) {
            return Err(privileged_plan(target, folder, exe, title, copy));
        }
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
    pub(super) fn write_game_file(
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
