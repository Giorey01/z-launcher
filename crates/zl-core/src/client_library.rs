//! The Steam games installed in a PC client's own library (DroidDeck keeps a Steam install with a
//! `steamapps` folder): the launcher reads the client's app manifests and adds one Steam game per
//! installed app, tied to that client, so it starts there and sits in the "PC" folder with the
//! art, descriptions and times of every Steam game.
//!
//! The folder is under `Android/data` of a volume (the client's `pc_import.steam_library` in the
//! data), which only Shizuku can read from Android 11: the reads go through the file access the
//! app gives the saves vault. Games already in the library (by app id) are left as they are, and
//! nothing is ever deleted: a game removed from the client stays until the user hides it.

use std::collections::BTreeMap;
use std::io::Read;

use zl_library::ScanProgress;
use zl_saves::{AccessError, FileAccess};
use zl_steam::{is_manifest_name, parse_manifest, InstalledApp};

use crate::error::CoreError;
use crate::Service;

/// Largest app manifest read; a real one is a few kilobytes.
const MANIFEST_MAX_BYTES: u64 = 256 * 1024;

/// Why games could not be read from a client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientImportProblem {
    /// The client is unknown or keeps no Steam library.
    NoLibrary,
    /// The library is there but the launcher cannot read it: Shizuku is needed (not installed,
    /// not running or not allowed).
    Unreachable,
    /// No volume has the client's library (nothing was ever installed there).
    NotFound,
}

/// The result of an import from a client.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientImport {
    /// Games fully installed in the client.
    pub installed: u32,
    /// Games still downloading in the client (not imported).
    pub downloading: u32,
    /// Game files written.
    pub added: u32,
    /// Installed games already in the library.
    pub present: u32,
    /// Why nothing could be read, when that happened.
    pub problem: Option<ClientImportProblem>,
}

/// What one volume's library gave.
enum VolumeRead {
    /// The apps of its manifests.
    Apps(Vec<InstalledApp>),
    /// The folder is not there.
    Missing,
    /// The folder could not be read.
    Unreachable,
}

/// The text of the file at `path`, at most [`MANIFEST_MAX_BYTES`].
fn read_text(access: &dyn FileAccess, path: &str) -> Result<String, AccessError> {
    let mut text = String::new();
    access
        .open(path)?
        .take(MANIFEST_MAX_BYTES)
        .read_to_string(&mut text)
        .map_err(|_| AccessError::Io)?;
    Ok(text)
}

/// The apps of the manifests in `dir`; a manifest that cannot be read or parsed is skipped.
fn read_library(access: &dyn FileAccess, dir: &str) -> VolumeRead {
    let entries = match access.list(dir) {
        Ok(entries) => entries,
        Err(AccessError::NotFound) => return VolumeRead::Missing,
        Err(_) => return VolumeRead::Unreachable,
    };
    let apps = entries
        .iter()
        .filter(|e| !e.is_dir && is_manifest_name(&e.name))
        .filter_map(|e| read_text(access, &format!("{dir}/{}", e.name)).ok())
        .filter_map(|text| parse_manifest(&text))
        .collect();
    VolumeRead::Apps(apps)
}

impl Service {
    /// The folder of `client`'s Steam library on each of `volumes` (absolute roots such as
    /// `/storage/1234-ABCD`); empty when the client keeps none.
    pub fn client_steam_libraries(&self, client: &str, volumes: &[String]) -> Vec<String> {
        let Some(relative) = self
            .pc_import_of(client)
            .and_then(|i| i.steam_library.clone())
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

    /// Adds the Steam games installed in `client` (see the module docs), reading its library on
    /// every one of `volumes`, then rescans when a game was added. `NotFound` when no games
    /// folder is enabled, `Io` when the Steam folder cannot be written.
    pub fn import_client_games(
        &self,
        client: &str,
        volumes: &[String],
        progress: &dyn ScanProgress,
    ) -> Result<ClientImport, CoreError> {
        let mut report = ClientImport::default();
        let dirs = self.client_steam_libraries(client, volumes);
        if dirs.is_empty() {
            report.problem = Some(ClientImportProblem::NoLibrary);
            return Ok(report);
        }
        let access = self.save_access();
        let (mut found_any, mut blocked) = (false, false);
        let mut apps: BTreeMap<u32, InstalledApp> = BTreeMap::new();
        for dir in &dirs {
            match read_library(access.as_ref(), dir) {
                VolumeRead::Apps(list) => {
                    found_any = true;
                    for app in list {
                        apps.entry(app.app_id).or_insert(app);
                    }
                }
                VolumeRead::Missing => {}
                VolumeRead::Unreachable => blocked = true,
            }
        }
        if !found_any {
            report.problem = Some(if blocked {
                ClientImportProblem::Unreachable
            } else {
                ClientImportProblem::NotFound
            });
            return Ok(report);
        }
        let (ready, pending): (Vec<_>, Vec<_>) = apps.into_values().partition(|a| a.installed);
        report.installed = u32::try_from(ready.len()).unwrap_or(u32::MAX);
        report.downloading = u32::try_from(pending.len()).unwrap_or(u32::MAX);
        let games: Vec<(u32, &str)> = ready.iter().map(|a| (a.app_id, a.name.as_str())).collect();
        (report.added, report.present) = self.write_steam_files(&games, Some(client))?;
        if report.added > 0 {
            self.scan(progress)?;
        }
        Ok(report)
    }
}
