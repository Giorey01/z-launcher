//! The settings of the PC games pipeline, kept in the settings table: the client used for
//! non-Steam games, the games storage folder of each client and the copy-instead-of-move option.

use zl_config::pc_games::{KEY_COPY_INSTEAD_OF_MOVE, KEY_DEFAULT_CLIENT, KEY_STORAGE_PREFIX};
use zl_platforms::PcStrategy;

use crate::error::CoreError;
use crate::Service;

/// A client that can run PC games from an exe, with what the user set for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PcClient {
    /// Emulator id (`droiddeck`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// How games are put into it.
    pub strategy: PcStrategy,
    /// Its games storage folder, when the user set one.
    pub storage: Option<String>,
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

    /// The PC clients that are installed (`packages` are the launcher activities on the device)
    /// and have an import strategy, in the order of the data, with their storage folder.
    pub fn pc_clients(&self, packages: &[String]) -> Result<Vec<PcClient>, CoreError> {
        let installed = self.platforms.detect_installed(packages).installed;
        let mut out = Vec::new();
        for emu in self.platforms.emulators() {
            let Some(import) = &emu.pc_import else {
                continue;
            };
            if installed.iter().any(|i| i.emulator == emu.id) {
                out.push(PcClient {
                    id: emu.id.clone(),
                    name: emu.name.clone(),
                    strategy: import.strategy,
                    storage: self.pc_storage(&emu.id)?,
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
    /// `InvalidInput` for an id that is not a client with an import strategy.
    pub fn set_pc_storage(&self, client: &str, path: Option<&str>) -> Result<(), CoreError> {
        self.pc_client_known(client)?;
        let path = path.map(str::trim).unwrap_or("");
        self.db().set_setting(&storage_key(client), path)?;
        Ok(())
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
