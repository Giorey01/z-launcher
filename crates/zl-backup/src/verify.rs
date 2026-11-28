//! Reading and checking a backup (`docs/spec/backup.md` §5, step 1): the manifest first, then
//! every entry against its size and SHA-256. Nothing is written.

use std::collections::HashSet;
use std::fs::File;
use std::path::Path;

use zip::ZipArchive;
use zl_config::app::DATABASE_FILE_NAME;

use crate::digest::{stream, Counter};
use crate::error::BackupError;
use crate::manifest::{parse, Manifest, DB_PREFIX, MANIFEST_NAME};
use crate::observe::{Observe, Phase};

/// Opens the ZIP at `path`.
fn open(path: &Path) -> Result<ZipArchive<File>, BackupError> {
    Ok(ZipArchive::new(File::open(path)?)?)
}

/// Reads and checks the manifest of the backup at `path`, without reading the entries. Fast: it
/// is what the app shows before asking for confirmation.
pub fn read_manifest(path: &Path) -> Result<Manifest, BackupError> {
    let mut zip = open(path)?;
    let mut file = zip
        .by_name(MANIFEST_NAME)
        .map_err(|_| BackupError::NotABackup)?;
    parse(&mut file)
}

/// Checks the whole backup at `path`: the manifest, the database entry, that the ZIP holds
/// exactly the entries listed, and each one's size and SHA-256.
pub fn verify(path: &Path, observer: &dyn Observe) -> Result<Manifest, BackupError> {
    let manifest = read_manifest(path)?;
    let mut zip = open(path)?;
    check_listing(&zip, &manifest)?;
    let mut counter = Counter {
        phase: Phase::Verify,
        done: 0,
        total: manifest.total_bytes(),
        observer,
    };
    for entry in &manifest.entries {
        let mut file = zip.by_name(&entry.path).map_err(|_| damaged(&entry.path))?;
        let mut nothing = |_: &[u8]| Ok(());
        let (size, sha256) =
            stream(&mut file, &mut counter, entry.size, &mut nothing).map_err(|e| match e {
                BackupError::TooLarge => damaged(&entry.path),
                other => other,
            })?;
        if size != entry.size || sha256 != entry.sha256 {
            return Err(damaged(&entry.path));
        }
    }
    Ok(manifest)
}

/// The entry `path` is wrong.
fn damaged(path: &str) -> BackupError {
    BackupError::Damaged {
        entry: path.to_string(),
    }
}

/// The manifest and the ZIP list the same files, once each, and the database is among them.
fn check_listing(zip: &ZipArchive<File>, manifest: &Manifest) -> Result<(), BackupError> {
    let db = format!("{DB_PREFIX}{DATABASE_FILE_NAME}");
    let listed: HashSet<&str> = manifest.entries.iter().map(|e| e.path.as_str()).collect();
    if listed.len() != manifest.entries.len() {
        return Err(BackupError::NotABackup);
    }
    if !listed.contains(db.as_str()) {
        return Err(damaged(&db));
    }
    let mut stored = HashSet::new();
    for name in zip.file_names() {
        if name == MANIFEST_NAME || name.ends_with('/') {
            continue;
        }
        if !listed.contains(name) || !stored.insert(name) {
            return Err(damaged(name));
        }
    }
    match listed.iter().find(|p| !stored.contains(*p)) {
        Some(missing) => Err(damaged(missing)),
        None => Ok(()),
    }
}
