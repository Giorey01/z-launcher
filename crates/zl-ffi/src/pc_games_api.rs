//! The PC games half of the [`Core`] object: examining a folder with an exe, adding it as a game
//! of the "PC" folder, and the settings of the pipeline (default client, storage folder of each
//! client, copy instead of move). The contract is in `docs/spec/pc-games.md`.

use std::path::Path;
use std::sync::Arc;

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;
use crate::scan::{Bridge, ScanListener};

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

/// An executable of a game folder that is a Windows image.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PcExecutable {
    /// Absolute path.
    pub path: String,
    /// Path inside the game folder, with `/` separators.
    pub relative: String,
    /// 32 or 64 (PE32 or PE32+).
    pub bits: u8,
    /// `x86`, `x64`, `arm64` or `other`.
    pub machine: String,
}

impl From<core::PcExecutable> for PcExecutable {
    /// Paths as text, the machine by its code.
    fn from(e: core::PcExecutable) -> Self {
        PcExecutable {
            path: e.path.to_string_lossy().into_owned(),
            relative: e.relative,
            bits: e.pe.bits,
            machine: e.pe.machine.as_str().to_string(),
        }
    }
}

/// What a folder holds, for the exe picker.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PcFolderExam {
    /// The title: the folder's name, cleaned.
    pub title: String,
    /// The executables that can be the game, in order (empty when `code` is `no_executable` or
    /// `not_pe`).
    pub executables: Vec<PcExecutable>,
    /// `None` when exactly one executable is left; else `no_executable`, `not_pe` or
    /// `ambiguous_executable` (the user picks from `executables`).
    pub code: Option<String>,
}

/// What to add.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PcGameRequest {
    /// The game folder (absolute path).
    pub folder: String,
    /// The exe to run, a path inside `folder`, when it was already chosen.
    pub exe: Option<String>,
    /// The title; the cleaned folder name when absent or blank.
    pub title: Option<String>,
    /// The client (emulator id); the default client of the settings when absent.
    pub client: Option<String>,
    /// The container the game runs in, for the clients that use one; the client's default of
    /// the settings when absent.
    pub container: Option<i64>,
    /// The id the client gave the game, for a client whose ids the user reads in it (`manual_id`,
    /// GameHub Lite); without it that client is refused with `needs_client_id`. Ignored by the
    /// other clients.
    pub client_id: Option<String>,
}

impl From<PcGameRequest> for core::PcGameRequest {
    /// Field by field.
    fn from(r: PcGameRequest) -> Self {
        core::PcGameRequest {
            folder: r.folder,
            exe: r.exe,
            title: r.title,
            client: r.client,
            container: r.container,
            client_id: r.client_id,
        }
    }
}

/// What the app does with its privileged file service before a game can be written down: put
/// the folder `source` at `target` (inside `Android/data`). Nothing was moved when the core made
/// it; the app hands it back unchanged to `finish_pc_placement`.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PcPlacement {
    /// The client (emulator id).
    pub client: String,
    /// The title of the game.
    pub title: String,
    /// The game folder to place (absolute path, readable by the app).
    pub source: String,
    /// Where it goes (absolute path, inside `Android/data` or `Android/obb`, not existing).
    pub target: String,
    /// The exe inside the folder, relative, with `/`.
    pub exe_relative: String,
    /// Keep the source (copy) instead of removing it after the copy (move).
    pub copy_instead: bool,
}

impl From<core::PcPlacement> for PcPlacement {
    /// Paths as text.
    fn from(p: core::PcPlacement) -> Self {
        PcPlacement {
            client: p.client,
            title: p.title,
            source: p.source.to_string_lossy().into_owned(),
            target: p.target.to_string_lossy().into_owned(),
            exe_relative: p.exe_relative,
            copy_instead: p.copy_instead,
        }
    }
}

impl From<PcPlacement> for core::PcPlacement {
    /// Paths from text.
    fn from(p: PcPlacement) -> Self {
        core::PcPlacement {
            client: p.client,
            title: p.title,
            source: p.source.into(),
            target: p.target.into(),
            exe_relative: p.exe_relative,
            copy_instead: p.copy_instead,
        }
    }
}

/// The result of adding a game.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum PcAddResult {
    /// The game is in the library.
    Added {
        /// Its id.
        game_id: i64,
    },
    /// Nothing was added.
    Refused {
        /// `no_executable`, `ambiguous_executable`, `not_pe`, `client_missing`,
        /// `client_unsupported`, `storage_not_set`, `storage_unreachable`, `move_failed`,
        /// `already_added`, `no_container`, `outside_drives`, `needs_client_id` or
        /// `bad_client_id` (the app adds `shizuku_not_installed`, `shizuku_not_running` and
        /// `shizuku_no_permission` when it cannot carry out a `NeedsPlacement`).
        code: String,
        /// For `ambiguous_executable`: what to choose from.
        candidates: Vec<PcExecutable>,
        /// For `already_added`: the game that has the exe.
        game_id: Option<i64>,
        /// For `needs_client_id`: the exe (absolute path) to pick in the client.
        exe: Option<String>,
    },
    /// Nothing was moved or written yet: the client's storage folder is inside `Android/data`.
    /// The app places the folder with its privileged service and calls `finish_pc_placement`.
    NeedsPlacement {
        /// What to place and where.
        placement: PcPlacement,
    },
}

impl From<core::PcAddOutcome> for PcAddResult {
    /// The code of the error, with the candidates or the game it carries.
    fn from(o: core::PcAddOutcome) -> Self {
        match o {
            core::PcAddOutcome::Added { game_id } => PcAddResult::Added { game_id },
            core::PcAddOutcome::NeedsPlacement { placement } => PcAddResult::NeedsPlacement {
                placement: placement.into(),
            },
            core::PcAddOutcome::Refused { error } => {
                let code = error.code().to_string();
                let (candidates, game_id, exe) = match error {
                    core::PcError::AmbiguousExecutable { candidates } => {
                        (candidates.into_iter().map(Into::into).collect(), None, None)
                    }
                    core::PcError::AlreadyAdded { game_id } => (Vec::new(), Some(game_id), None),
                    core::PcError::NeedsClientId { exe } => {
                        (Vec::new(), None, Some(exe.to_string_lossy().into_owned()))
                    }
                    _ => (Vec::new(), None, None),
                };
                PcAddResult::Refused {
                    code,
                    candidates,
                    game_id,
                    exe,
                }
            }
        }
    }
}

/// A drive of a client's containers: a Windows letter and the Android folder it shows.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PcDrive {
    /// Upper case letter, no colon (`D`).
    pub letter: String,
    /// Absolute Android path of the folder.
    pub root: String,
}

/// A client that can run PC games from an exe, installed on the device.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PcClient {
    /// Emulator id (`droiddeck`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// The installed package that provides it: what to open when the user has to do something in
    /// the client.
    pub package: String,
    /// How games are put into it (`scanned_folder`, `scanned_folder_with_id`, `boot_exe`,
    /// `desktop_shortcut` or `manual_id`).
    pub strategy: String,
    /// Its games storage folder, when the user set one.
    pub storage: Option<String>,
    /// Whether its games run in a container the user chooses.
    pub needs_container: bool,
    /// Its default container, when the user set one.
    pub container: Option<i64>,
    /// The drives its containers see (empty when its strategy does not use drives).
    pub drives: Vec<PcDrive>,
    /// Where a volume usually keeps the folder the client scans, relative to the volume's root
    /// (`GameNative/CustomGames`): a hint for the storage folder setting.
    pub storage_hint: Option<String>,
    /// Whether the user has to copy the id of each game from the client (`manual_id`).
    pub needs_client_id: bool,
    /// Where the client keeps its games storage by default on a volume, relative to the
    /// volume's root (`Android/data/com.droiddeck.launcher/files/steam`); see
    /// `pc_default_storages`.
    pub default_storage: Option<String>,
    /// Whether the storage folder the user set is inside `Android/data` or `Android/obb`, where
    /// adding a game needs Shizuku.
    pub storage_restricted: bool,
    /// Whether the client keeps a Steam library of its own whose installed games can be brought
    /// in (`import_client_games`).
    pub has_steam_library: bool,
}

impl From<core::PcClient> for PcClient {
    /// The strategy by its code.
    fn from(c: core::PcClient) -> Self {
        PcClient {
            id: c.id,
            name: c.name,
            package: c.package,
            strategy: c.strategy.as_str().to_string(),
            storage: c.storage,
            needs_container: c.needs_container,
            container: c.container,
            drives: c
                .drives
                .into_iter()
                .map(|d| PcDrive {
                    letter: d.letter,
                    root: d.root,
                })
                .collect(),
            storage_hint: c.storage_hint,
            needs_client_id: c.needs_client_id,
            default_storage: c.default_storage,
            storage_restricted: c.storage_restricted,
            has_steam_library: c.has_steam_library,
        }
    }
}

#[uniffi::export]
impl Core {
    /// Looks at a game folder: its executables (installers dropped, headers read) and the title.
    /// Works on any folder; it changes nothing.
    pub fn examine_pc_folder(&self, folder: String) -> PcFolderExam {
        let path = Path::new(&folder);
        match core::examine_folder(path) {
            Ok(exam) => {
                let code = (exam.executables.len() > 1).then(|| "ambiguous_executable".into());
                PcFolderExam {
                    title: exam.title,
                    executables: exam.executables.into_iter().map(Into::into).collect(),
                    code,
                }
            }
            Err(e) => PcFolderExam {
                title: core::title_of_folder(path),
                executables: Vec::new(),
                code: Some(e.code().to_string()),
            },
        }
    }

    /// Adds a PC game from a folder (examine, place the folder in the client's storage, write
    /// `windows/<Title>.localgameid`, rescan). A refusal is a `PcAddResult::Refused` with its
    /// code; `CoreError` is for what broke. Blocks (it may copy a whole game): call it off the
    /// main thread.
    pub fn add_pc_game(
        &self,
        request: PcGameRequest,
        listener: Arc<dyn ScanListener>,
    ) -> Res<PcAddResult> {
        let outcome = self
            .service()
            .add_pc_game(&request.into(), &Bridge(listener))?;
        Ok(outcome.into())
    }

    /// Finishes an add answered with `PcAddResult::NeedsPlacement`, once the app has put the
    /// folder at `placement.target`: writes the game file and rescans. The plan is checked
    /// against the settings again; one that does not match is `InvalidInput`. Blocks (it
    /// rescans): call it off the main thread.
    pub fn finish_pc_placement(
        &self,
        placement: PcPlacement,
        listener: Arc<dyn ScanListener>,
    ) -> Res<PcAddResult> {
        let outcome = self
            .service()
            .finish_pc_placement(&placement.into(), &Bridge(listener))?;
        Ok(outcome.into())
    }

    /// The folders `client` keeps its games in by default on each of `volumes` (roots of the
    /// removable volumes), in the same order; empty when the client has no default.
    pub fn pc_default_storages(&self, client: String, volumes: Vec<String>) -> Vec<String> {
        self.service().pc_default_storages(&client, &volumes)
    }

    /// The installed clients that have a PC import strategy, with their storage folder.
    pub fn pc_clients(&self, packages: Vec<String>) -> Res<Vec<PcClient>> {
        let clients = self.service().pc_clients(&packages)?;
        Ok(clients.into_iter().map(Into::into).collect())
    }

    /// The client used for non-Steam games when none is chosen for the game.
    pub fn pc_default_client(&self) -> Res<Option<String>> {
        Ok(self.service().pc_default_client()?)
    }

    /// Sets (or with `None` clears) the default client; a client without a strategy is
    /// `InvalidInput`.
    pub fn set_pc_default_client(&self, client: Option<String>) -> Res<()> {
        Ok(self.service().set_pc_default_client(client.as_deref())?)
    }

    /// The games storage folder the user set for `client`.
    pub fn pc_storage(&self, client: String) -> Res<Option<String>> {
        Ok(self.service().pc_storage(&client)?)
    }

    /// Sets (or with `None` clears) the games storage folder of `client`; a client without a
    /// strategy is `InvalidInput`.
    pub fn set_pc_storage(&self, client: String, path: Option<String>) -> Res<()> {
        Ok(self.service().set_pc_storage(&client, path.as_deref())?)
    }

    /// The default container of `client` (the games that name none run in it).
    pub fn pc_container(&self, client: String) -> Res<Option<i64>> {
        Ok(self.service().pc_container(&client)?)
    }

    /// Sets (or with `None` clears) the default container of `client`; a client that does not
    /// run games in containers, or a negative id, is `InvalidInput`.
    pub fn set_pc_container(&self, client: String, id: Option<i64>) -> Res<()> {
        Ok(self.service().set_pc_container(&client, id)?)
    }

    /// The Windows path of `android_path` in the containers of `client` (`D:\Games\Foo`), or
    /// `None` when the client has no drives or the path is under none of them. Computed, never
    /// stored.
    pub fn pc_windows_path(&self, client: String, android_path: String) -> Option<String> {
        self.service().pc_windows_path(&client, &android_path)
    }

    /// Whether adding a game copies its folder instead of moving it.
    pub fn pc_copy_instead_of_move(&self) -> Res<bool> {
        Ok(self.service().pc_copy_instead_of_move()?)
    }

    /// Turns copy-instead-of-move on or off.
    pub fn set_pc_copy_instead_of_move(&self, copy: bool) -> Res<()> {
        Ok(self.service().set_pc_copy_instead_of_move(copy)?)
    }
}
