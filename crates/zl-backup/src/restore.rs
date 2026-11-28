//! Restoring a backup (`docs/spec/backup.md` §5). The work is split so the caller can put its own
//! steps between ours: [`check`] verifies, the caller takes its safety backup, [`prepare`] unpacks
//! and readies the database away from the live files, and [`commit`] swaps them in once the
//! caller has closed its database.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use zl_archive::{ArchiveExtractor, ExtractOptions};
use zl_config::app::DATABASE_FILE_NAME;
use zl_config::backup as cfg;
use zl_db::{migrations, Db, PathMapper};

use crate::error::BackupError;
use crate::manifest::{Group, Manifest, DB_PREFIX, FILES_PREFIX};
use crate::observe::{Observer, Phase, Progress};
use crate::remap::{Mapped, Remapper};
use crate::swap::Swap;
use crate::verify::verify;

/// What a restored path was about when it could not be placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedKind {
    /// A ROM folder of the library.
    RomFolder,
    /// The save folder of an emulator.
    SaveFolder,
}

/// A path the restore could not place on this device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unmapped {
    /// What the path was.
    pub kind: UnmappedKind,
    /// The path as it is in the backup (and, since it could not move, as it stays).
    pub path: String,
}

/// What a restore did, for the app to tell the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreReport {
    /// App version that made the backup.
    pub app_version: String,
    /// Unix seconds when the backup was made.
    pub created: i64,
    /// Schema of the database in the backup (it was migrated to the current one if older).
    pub from_schema: u32,
    /// Stored paths rewritten.
    pub paths_changed: u64,
    /// Folders that could not be placed.
    pub unmapped: Vec<Unmapped>,
    /// The saves vault versions were dropped because the backup has no vault files.
    pub vault_dropped: bool,
}

/// A backup unpacked and ready to swap in.
pub struct Prepared {
    /// The working folder holding `db/` and `files/`.
    staging: PathBuf,
    /// The manifest of the backup.
    manifest: Manifest,
    /// What the preparation did.
    pub report: RestoreReport,
}

/// The working folder of a restore inside `data_dir`.
pub fn staging_dir(data_dir: &Path) -> PathBuf {
    data_dir.join(cfg::RESTORE_STAGING_DIR)
}

/// Removes what a restore left in its working folder.
pub fn cleanup(data_dir: &Path) {
    let _ = fs::remove_dir_all(staging_dir(data_dir));
}

/// Verifies the backup at `archive` and checks its database is not from a newer app. Nothing
/// is written.
pub fn check(archive: &Path, observer: &Observer) -> Result<Manifest, BackupError> {
    let manifest = verify(archive, observer.as_ref())?;
    let supported = migrations::MIGRATIONS.len() as u32;
    if manifest.schema_version > supported {
        return Err(BackupError::NewerDatabase);
    }
    Ok(manifest)
}

/// Unpacks `archive` (already [`check`]ed as `manifest`) into the working folder and readies the
/// database there: migrated, paths moved to this device, vault rows dropped if the vault files
/// are not in the backup. The live files are not touched.
pub fn prepare(
    archive: &Path,
    manifest: Manifest,
    data_dir: &Path,
    storage_roots: &[String],
    observer: &Observer,
) -> Result<Prepared, BackupError> {
    cleanup(data_dir);
    let staging = staging_dir(data_dir);
    let result = extract(archive, &staging, observer).and_then(|()| {
        observer.on_progress(Progress {
            phase: Phase::Remap,
            done: 0,
            total: 0,
        });
        ready_database(&manifest, &staging, data_dir, storage_roots)
    });
    match result {
        Ok(report) => Ok(Prepared {
            staging,
            manifest,
            report,
        }),
        Err(e) => {
            cleanup(data_dir);
            Err(e)
        }
    }
}

/// Unpacks the archive with `zl-archive`, whose path checks and all-or-nothing rollback apply;
/// a stop request of the observer stops the extraction.
fn extract(archive: &Path, staging: &Path, observer: &Observer) -> Result<(), BackupError> {
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&cancel);
    let seen = Arc::clone(observer);
    let progress: zl_archive::Progress = Arc::new(move |done, total| {
        seen.on_progress(Progress {
            phase: Phase::Extract,
            done,
            total,
        });
        if seen.is_cancelled() {
            flag.store(true, Ordering::Relaxed);
        }
    });
    let options = ExtractOptions {
        password: None,
        progress: Some(progress),
        cancel: Some(cancel),
    };
    ArchiveExtractor::extract_with(archive, staging, &options)?;
    Ok(())
}

/// Opens the unpacked database (which migrates it), moves its paths and drops dangling vault rows.
fn ready_database(
    manifest: &Manifest,
    staging: &Path,
    data_dir: &Path,
    storage_roots: &[String],
) -> Result<RestoreReport, BackupError> {
    let db = Db::open(&staging.join(DB_PREFIX).join(DATABASE_FILE_NAME))?;
    let remapper = Remapper::new(manifest, &data_dir.to_string_lossy(), storage_roots);
    let unmapped = unmapped_folders(&db, &remapper)?;
    let mapper: PathMapper = Arc::new(move |path| match remapper.map(path) {
        Mapped::To(new) => Some(new),
        _ => None,
    });
    let paths_changed = db.remap_paths(mapper, &cfg::PATH_SETTING_ROWS)?;
    let vault_dropped = !manifest.has_group(Group::Saves) && db.clear_save_snapshots()? > 0;
    Ok(RestoreReport {
        app_version: manifest.app_version.clone(),
        created: manifest.created,
        from_schema: manifest.schema_version,
        paths_changed,
        unmapped,
        vault_dropped,
    })
}

/// The ROM folders and save folders of `db` that `remapper` cannot place.
fn unmapped_folders(db: &Db, remapper: &Remapper) -> Result<Vec<Unmapped>, BackupError> {
    let mut lost = Vec::new();
    let mut check = |kind, path: &str| {
        if matches!(remapper.map(path), Mapped::Unmapped(_)) {
            lost.push(Unmapped {
                kind,
                path: path.to_string(),
            });
        }
    };
    for root in db.list_roots()? {
        check(UnmappedKind::RomFolder, &root.path);
    }
    let mut folders: Vec<_> = db.save_folders()?.into_iter().collect();
    folders.sort();
    for (_, path) in folders {
        check(UnmappedKind::SaveFolder, &path);
    }
    Ok(lost)
}

/// Swaps the prepared files into `data_dir`. The caller must have closed its database first and
/// reopens it after. On a failure every replacement is undone and the error returned.
pub fn commit(prepared: Prepared, data_dir: &Path) -> Result<RestoreReport, BackupError> {
    let mut swap = Swap::default();
    let result = replace_all(&mut swap, &prepared, data_dir);
    match result {
        Ok(()) => swap.finish(),
        Err(_) => swap.rollback(),
    }
    cleanup(data_dir);
    result?;
    Ok(prepared.report)
}

/// Replaces the database and the folders of the backup's groups.
fn replace_all(swap: &mut Swap, prepared: &Prepared, data_dir: &Path) -> Result<(), BackupError> {
    let staged_db = prepared.staging.join(DB_PREFIX).join(DATABASE_FILE_NAME);
    let live_db = data_dir.join(DATABASE_FILE_NAME);
    for suffix in ["-wal", "-shm"] {
        let mut name = live_db.as_os_str().to_os_string();
        name.push(suffix);
        swap.replace(Path::new(&name), None)?;
    }
    swap.replace(&live_db, Some(&staged_db))?;
    let mut dirs: Vec<&str> = cfg::ESSENTIAL_DIRS.to_vec();
    dirs.extend(
        Group::ALL
            .iter()
            .filter(|g| prepared.manifest.has_group(**g))
            .map(|g| g.dir()),
    );
    for dir in dirs {
        let staged = prepared.staging.join(FILES_PREFIX).join(dir);
        swap.replace(
            &data_dir.join(dir),
            staged.exists().then_some(staged.as_path()),
        )?;
    }
    Ok(())
}
