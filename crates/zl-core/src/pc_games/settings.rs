//! The settings of the PC games pipeline, kept in the settings table: the client used for
//! non-Steam games, the games storage folder of each client and the copy-instead-of-move option.

use zl_config::pc_games::{
    GAMENATIVE_STORAGE_HINT, KEY_CONTAINER_PREFIX, KEY_COPY_INSTEAD_OF_MOVE, KEY_DEFAULT_CLIENT,
    KEY_STORAGE_PREFIX,
};
use zl_platforms::{PcDrive, PcStrategy};

use crate::error::CoreError;
use crate::Service;

/// A client that can run PC games from an exe, with what the user set for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcClient {
    /// Emulator id (`droiddeck`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// The installed package that provides it (the first one of the data that is installed),
    /// the one to open when the user has to do something in the client.
    pub package: String,
    /// How games are put into it.
    pub strategy: PcStrategy,
    /// Its games storage folder, when the user set one.
    pub storage: Option<String>,
    /// Whether its games run in a container the user chooses.
    pub needs_container: bool,
    /// Its default container, when the user set one.
    pub container: Option<i64>,
    /// The drives its containers see (empty for the strategies that do not use drives).
    pub drives: Vec<PcDrive>,
    /// Where a volume usually keeps the folder the client scans, relative to the volume's root
    /// (`GameNative/CustomGames`): a suggestion for the storage setting.
    pub storage_hint: Option<String>,
    /// Whether the user has to copy the id of the game from the client (GameHub Lite).
    pub needs_client_id: bool,
    /// Where the client keeps its games storage by default on a volume, relative to the
    /// volume's root; the app offers it for each removable volume.
    pub default_storage: Option<String>,
    /// Whether the storage folder the user set is inside `Android/data` or `Android/obb`, where
    /// adding a game needs Shizuku (`docs/spec/pc-games.md` §3.6).
    pub storage_restricted: bool,
    /// Whether the client keeps a Steam library of its own whose installed games the launcher
    /// can bring in (`import_client_games`).
    pub has_steam_library: bool,
}

/// The settings key of the default container of `client`.
fn container_key(client: &str) -> String {
    format!("{KEY_CONTAINER_PREFIX}{client}")
}

/// The settings key of the storage folder of `client`.
fn storage_key(client: &str) -> String {
    format!("{KEY_STORAGE_PREFIX}{client}")
}

impl Service {
    /// Whether `id` is a client with a PC import strategy; `InvalidInput` when it is not.
    pub(crate) fn pc_client_known(&self, id: &str) -> Result<(), CoreError> {
        match self.platforms.emulator(id) {
            Some(e) if e.pc_import.is_some() => Ok(()),
            _ => Err(CoreError::InvalidInput),
        }
    }

    /// The folders `client` keeps its games in by default on each of `volumes` (roots of
    /// removable volumes, as the app lists them), in the same order; empty when the client has no
    /// default (the data's `pc_import.default_storage`) or is unknown.
    pub fn pc_default_storages(&self, client: &str, volumes: &[String]) -> Vec<String> {
        let Some(relative) = self
            .pc_import_of(client)
            .and_then(|i| i.default_storage.as_deref())
        else {
            return Vec::new();
        };
        volumes
            .iter()
            .map(|v| v.trim_end_matches('/'))
            .filter(|v| v.starts_with('/'))
            .map(|v| format!("{v}/{relative}"))
            .collect()
    }

    /// The PC clients that are installed (`packages` are the launcher activities on the device)
    /// and have an import strategy, in the order of the data, with their storage folder.
    pub fn pc_clients(&self, packages: &[String]) -> Result<Vec<PcClient>, CoreError> {
        let installed = self.platforms.detect_installed(packages).installed;
        let mut out = Vec::new();
        for emu in self.platforms.emulators() {
            let Some(import) = &emu.pc_import else {
                continue;
            };
            let found = installed.iter().find(|i| i.emulator == emu.id);
            if let Some(package) = found.and_then(|i| i.packages.first()) {
                let storage = self.pc_storage(&emu.id)?;
                out.push(PcClient {
                    id: emu.id.clone(),
                    name: emu.name.clone(),
                    package: package.clone(),
                    strategy: import.strategy,
                    storage_restricted: storage
                        .as_deref()
                        .is_some_and(|p| self.pc_path_restricted(p)),
                    storage,
                    needs_container: import.strategy.needs_container(),
                    container: self.pc_container(&emu.id)?,
                    drives: import.drives.clone(),
                    storage_hint: (import.strategy == PcStrategy::ScannedFolderWithId)
                        .then(|| GAMENATIVE_STORAGE_HINT.to_string()),
                    needs_client_id: import.strategy == PcStrategy::ManualId,
                    default_storage: import.default_storage.clone(),
                    has_steam_library: import.steam_library.is_some(),
                });
            }
        }
        Ok(out)
    }

    /// The client used for non-Steam games when none is chosen for the game, if one is set.
    pub fn pc_default_client(&self) -> Result<Option<String>, CoreError> {
        let stored = self.db().setting(KEY_DEFAULT_CLIENT)?;
        Ok(stored.filter(|c| !c.is_empty()))
    }

    /// Sets (or with `None` clears) the default client. `InvalidInput` for an id that is not a
    /// client with an import strategy.
    pub fn set_pc_default_client(&self, client: Option<&str>) -> Result<(), CoreError> {
        if let Some(id) = client {
            self.pc_client_known(id)?;
        }
        self.db()
            .set_setting(KEY_DEFAULT_CLIENT, client.unwrap_or(""))?;
        Ok(())
    }

    /// The games storage folder the user set for `client`.
    pub fn pc_storage(&self, client: &str) -> Result<Option<String>, CoreError> {
        let stored = self.db().setting(&storage_key(client))?;
        Ok(stored.filter(|p| !p.is_empty()))
    }

    /// Sets (or with `None` or a blank path clears) the games storage folder of `client`.
    /// `InvalidInput` for an id that is not a client with an import strategy, or one that has no
    /// storage folder (the games of `manual_id` clients are added in the client).
    pub fn set_pc_storage(&self, client: &str, path: Option<&str>) -> Result<(), CoreError> {
        self.pc_client_known(client)?;
        if self.pc_import_of(client).map(|i| i.strategy) == Some(PcStrategy::ManualId) {
            return Err(CoreError::InvalidInput);
        }
        let path = path.map(str::trim).unwrap_or("");
        self.db().set_setting(&storage_key(client), path)?;
        Ok(())
    }

    /// The container the games of `client` run in when the game has none of its own. Container
    /// ids are numbers of the client's private data: the user types one, we cannot read them.
    pub fn pc_container(&self, client: &str) -> Result<Option<i64>, CoreError> {
        let stored = self.db().setting(&container_key(client))?;
        Ok(stored.and_then(|v| v.trim().parse().ok()))
    }

    /// Sets (or with `None` clears) the default container of `client`. `InvalidInput` for a
    /// client that does not run games in containers, or a negative id.
    pub fn set_pc_container(&self, client: &str, id: Option<i64>) -> Result<(), CoreError> {
        let needs = self
            .platforms
            .emulator(client)
            .and_then(|e| e.pc_import.as_ref())
            .is_some_and(|i| i.strategy.needs_container());
        if !needs || id.is_some_and(|n| n < 0) {
            return Err(CoreError::InvalidInput);
        }
        let text = id.map(|n| n.to_string()).unwrap_or_default();
        self.db().set_setting(&container_key(client), &text)?;
        Ok(())
    }

    /// The Windows path of `android_path` through the drives of `client`; `None` when the client
    /// is unknown, has no drives, or the path is under none of them.
    pub fn pc_windows_path(&self, client: &str, android_path: &str) -> Option<String> {
        self.pc_import_of(client)?.windows_path(android_path)
    }

    /// Whether adding a game copies its folder instead of moving it.
    pub fn pc_copy_instead_of_move(&self) -> Result<bool, CoreError> {
        let stored = self.db().setting(KEY_COPY_INSTEAD_OF_MOVE)?;
        Ok(stored.as_deref() == Some("1"))
    }

    /// Turns copy-instead-of-move on or off.
    pub fn set_pc_copy_instead_of_move(&self, copy: bool) -> Result<(), CoreError> {
        self.db()
            .set_setting(KEY_COPY_INSTEAD_OF_MOVE, if copy { "1" } else { "0" })?;
        Ok(())
    }
}
