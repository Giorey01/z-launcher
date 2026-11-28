//! The manifest of a backup (`docs/spec/backup.md` §3): what the ZIP holds, with sizes and
//! SHA-256, and the facts a restore needs to remap paths and to refuse a newer format.

use std::io::Read;

use serde::{Deserialize, Serialize};
use zl_config::backup as cfg;

use crate::error::BackupError;

/// Name of the manifest inside the ZIP. A format fact.
pub const MANIFEST_NAME: &str = "manifest.json";
/// Folder of the database inside the ZIP. A format fact.
pub const DB_PREFIX: &str = "db/";
/// Folder of the data folder's files inside the ZIP. A format fact.
pub const FILES_PREFIX: &str = "files/";
/// The `format` of the manifest. A format fact.
const FORMAT: &str = "zl-backup";
/// The `version` of the manifest this code writes and the newest it reads. A format fact.
pub const VERSION: u32 = 1;
/// The only value of `secrets` there is: the keys are never in a backup. A format fact.
const SECRETS_EXCLUDED: &str = "excluded";

/// Why a backup was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The user asked for it.
    Manual,
    /// The weekly schedule.
    Automatic,
    /// The copy of the current state taken before a restore.
    Safety,
}

impl Kind {
    /// The spelling used in manifests and file names.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Manual => "manual",
            Kind::Automatic => "automatic",
            Kind::Safety => "safety",
        }
    }

    /// The kind spelled `text`, if it is one.
    pub fn parse(text: &str) -> Option<Kind> {
        [Kind::Manual, Kind::Automatic, Kind::Safety]
            .into_iter()
            .find(|k| k.as_str() == text)
    }
}

/// An optional part of a backup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// The files of the saves vault.
    Saves,
    /// The downloaded art.
    Media,
}

impl Group {
    /// Every optional group.
    pub const ALL: [Group; 2] = [Group::Saves, Group::Media];

    /// The folder of the data folder the group is.
    pub fn dir(self) -> &'static str {
        match self {
            Group::Saves => zl_config::saves::STORE_DIR,
            Group::Media => cfg::MEDIA_DIR,
        }
    }
}

/// A file listed in the manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Path inside the ZIP, with `/`.
    pub path: String,
    /// Size in bytes.
    pub size: u64,
    /// Lower-case hex SHA-256.
    pub sha256: String,
}

/// The manifest of a backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always `zl-backup`.
    pub format: String,
    /// Version of the format.
    pub version: u32,
    /// Why the backup was made.
    pub kind: Kind,
    /// Version of the app that wrote it.
    pub app_version: String,
    /// `user_version` of the database in the backup.
    pub schema_version: u32,
    /// Unix seconds.
    pub created: i64,
    /// The app data folder when the backup was made.
    pub data_dir: String,
    /// The storage roots when the backup was made.
    pub storage_roots: Vec<String>,
    /// The optional parts included.
    pub groups: Vec<Group>,
    /// Always `excluded`.
    pub secrets: String,
    /// Every file of the ZIP except the manifest.
    pub entries: Vec<Entry>,
}

impl Manifest {
    /// A manifest with the identity of the backup and no entries yet.
    pub fn new(kind: Kind, app_version: &str, created: i64) -> Manifest {
        Manifest {
            format: FORMAT.to_string(),
            version: VERSION,
            kind,
            app_version: app_version.to_string(),
            schema_version: 0,
            created,
            data_dir: String::new(),
            storage_roots: Vec::new(),
            groups: Vec::new(),
            secrets: SECRETS_EXCLUDED.to_string(),
            entries: Vec::new(),
        }
    }

    /// Total bytes of the entries.
    pub fn total_bytes(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }

    /// Whether the optional `group` is part of the backup.
    pub fn has_group(&self, group: Group) -> bool {
        self.groups.contains(&group)
    }
}

/// Reads and checks a manifest from `reader` (at most [`cfg::MAX_MANIFEST_BYTES`]): the format
/// must be ours, the version not newer than this code, the entries few and their paths safe.
pub fn parse(reader: &mut dyn Read) -> Result<Manifest, BackupError> {
    let mut text = Vec::new();
    reader
        .take(cfg::MAX_MANIFEST_BYTES + 1)
        .read_to_end(&mut text)?;
    if text.len() as u64 > cfg::MAX_MANIFEST_BYTES {
        return Err(BackupError::TooLarge);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&text).map_err(|_| BackupError::NotABackup)?;
    if value.get("format").and_then(|v| v.as_str()) != Some(FORMAT) {
        return Err(BackupError::NotABackup);
    }
    let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    if version > VERSION {
        return Err(BackupError::NewerFormat { found: version });
    }
    let manifest: Manifest = serde_json::from_value(value).map_err(|_| BackupError::NotABackup)?;
    check(&manifest)?;
    Ok(manifest)
}

/// The limits and path rules every manifest must meet.
fn check(manifest: &Manifest) -> Result<(), BackupError> {
    if manifest.version == 0 || manifest.entries.len() > cfg::MAX_ENTRIES {
        return Err(BackupError::NotABackup);
    }
    if manifest.total_bytes() > cfg::MAX_RESTORE_BYTES {
        return Err(BackupError::TooLarge);
    }
    for entry in &manifest.entries {
        if !safe_path(&entry.path) {
            return Err(BackupError::UnsafeEntry {
                entry: entry.path.clone(),
            });
        }
    }
    Ok(())
}

/// True for a relative path with `/`, no empty, `.` or `..` part, no `\` and no NUL.
pub fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', '\0'])
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}
