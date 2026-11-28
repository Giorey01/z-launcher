//! Backup and restore of the whole configuration as the apps use it (RF-71): make a backup,
//! read one before asking the user, restore one, and the small choices around them (the weekly
//! backup, the folder). The format and the rules are in `docs/spec/backup.md`; the work on the
//! files is in `zl-backup`. This module owns what only the service knows: the live database, the
//! saves vault lock and the hashing that must not run during a restore.

use std::path::Path;
use std::sync::{MutexGuard, PoisonError, TryLockError};
use std::time::{SystemTime, UNIX_EPOCH};

use zl_backup::{CreateRequest, Manifest, Observe, Observer};
use zl_config::backup as cfg;
use zl_db::Db;

pub use zl_backup::names::BackupName;
pub use zl_backup::{
    Group as BackupGroup, Kind as BackupKind, Phase as BackupPhase, Progress as BackupProgress,
    RestoreReport as BackupRestoreReport, Unmapped as BackupUnmapped,
    UnmappedKind as BackupUnmappedKind,
};

use crate::error::CoreError;
use crate::hashing::HashRun;
use crate::Service;

/// What a backup is made of and where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupPlan {
    /// The ZIP to write (a file the core may replace).
    pub dest: String,
    /// Why the backup is made.
    pub kind: BackupKind,
    /// The optional parts to include.
    pub groups: Vec<BackupGroup>,
    /// The storage roots of this device, for remapping on another one.
    pub storage_roots: Vec<String>,
    /// Version of the running app.
    pub app_version: String,
}

/// What a restore starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestorePlan {
    /// The ZIP to restore.
    pub archive: String,
    /// Folder where the safety backup of the current state is written.
    pub safety_dir: String,
    /// The storage roots of this device.
    pub storage_roots: Vec<String>,
    /// Version of the running app.
    pub app_version: String,
}

/// A backup that was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupSummary {
    /// Files in the ZIP, the database included.
    pub entries: u32,
    /// Size of the ZIP in bytes.
    pub bytes: u64,
    /// Schema of the database in it.
    pub schema_version: u32,
}

/// What a backup says about itself, read from its manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupInfo {
    /// Why it was made.
    pub kind: BackupKind,
    /// Version of the app that made it.
    pub app_version: String,
    /// Unix seconds.
    pub created: i64,
    /// Schema of its database.
    pub schema_version: u32,
    /// The optional parts it holds.
    pub groups: Vec<BackupGroup>,
    /// Files in it.
    pub entries: u32,
    /// Bytes of its content, uncompressed.
    pub bytes: u64,
}

impl From<&Manifest> for BackupInfo {
    /// The facts of a manifest.
    fn from(m: &Manifest) -> Self {
        BackupInfo {
            kind: m.kind,
            app_version: m.app_version.clone(),
            created: m.created,
            schema_version: m.schema_version,
            groups: m.groups.clone(),
            entries: m.entries.len() as u32,
            bytes: m.total_bytes(),
        }
    }
}

/// Unix seconds now.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// An error with `code` and no subject.
fn refused(code: &str) -> CoreError {
    CoreError::Backup {
        code: code.to_string(),
        subject: String::new(),
    }
}

/// The name of a backup of `kind` made now.
pub fn backup_file_name(kind: BackupKind) -> String {
    zl_backup::names::file_name(kind, now())
}

/// The backups among `names` (a folder listing), newest first.
pub fn list_backups(names: &[String]) -> Vec<BackupName> {
    zl_backup::names::list(names)
}

/// The names among `names` to delete so only the newest automatic and safety backups stay.
pub fn backups_to_delete(names: &[String]) -> Vec<String> {
    zl_backup::names::to_delete(names)
}

/// Whether the weekly backup is due, given the names in the backup folder.
pub fn backup_is_due(names: &[String]) -> bool {
    zl_backup::names::is_due(names, now())
}

/// Tells the safety backup's progress as the restore's own `Safety` phase.
struct AsSafety(Observer);

impl Observe for AsSafety {
    /// The copy's database and file phases both count as the safety copy.
    fn on_progress(&self, progress: BackupProgress) {
        self.0.on_progress(BackupProgress {
            phase: BackupPhase::Safety,
            ..progress
        });
    }

    /// The same stop request.
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

impl Service {
    /// Takes the lock every backup and restore holds; `busy` when another one runs.
    fn backup_lock(&self) -> Result<MutexGuard<'_, ()>, CoreError> {
        match self.backup.try_lock() {
            Ok(guard) => Ok(guard),
            Err(TryLockError::Poisoned(e)) => Ok(e.into_inner()),
            Err(TryLockError::WouldBlock) => Err(refused("busy")),
        }
    }

    /// Writes the backup of `plan` while the vault's files stand still.
    fn write_backup(
        &self,
        plan: &BackupPlan,
        observer: &dyn Observe,
    ) -> Result<Manifest, CoreError> {
        let _vault = self
            .saves
            .busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let snapshot = |dest: &Path| zl_backup::snapshot_database(&self.db(), dest);
        let request = CreateRequest {
            snapshot: &snapshot,
            data_dir: &self.data_dir,
            dest: Path::new(&plan.dest),
            kind: plan.kind,
            groups: &plan.groups,
            app_version: &plan.app_version,
            storage_roots: &plan.storage_roots,
            created: now(),
        };
        Ok(zl_backup::create(&request, observer)?)
    }

    /// Makes the backup of `plan`, telling `observer` how it goes.
    pub fn create_backup(
        &self,
        plan: &BackupPlan,
        observer: &Observer,
    ) -> Result<BackupSummary, CoreError> {
        let _lock = self.backup_lock()?;
        let manifest = self.write_backup(plan, observer.as_ref())?;
        let bytes = std::fs::metadata(&plan.dest)
            .map_err(|_| CoreError::Io)?
            .len();
        Ok(BackupSummary {
            entries: manifest.entries.len() as u32,
            bytes,
            schema_version: manifest.schema_version,
        })
    }

    /// What the backup at `path` says about itself; refuses a file that is not a backup and a
    /// newer format, so the app can say so before asking for confirmation. Reads only the manifest.
    pub fn inspect_backup(&self, path: &str) -> Result<BackupInfo, CoreError> {
        let manifest = zl_backup::read_manifest(Path::new(path))?;
        Ok(BackupInfo::from(&manifest))
    }

    /// Restores the backup of `plan`: verifies it, writes a safety backup of the current state,
    /// unpacks and readies the new state away from the live files, then swaps it in with the
    /// database closed (`docs/spec/backup.md` §5). Nothing changes if a step before the swap fails;
    /// a failure in the swap puts everything back.
    pub fn restore_backup(
        &self,
        plan: &RestorePlan,
        observer: &Observer,
    ) -> Result<BackupRestoreReport, CoreError> {
        let _lock = self.backup_lock()?;
        if self.hash_status()?.run != HashRun::Idle {
            return Err(refused("busy"));
        }
        let archive = Path::new(&plan.archive);
        let manifest = zl_backup::check(archive, observer)?;
        self.safety_backup(plan, observer)?;
        let prepared = zl_backup::prepare(
            archive,
            manifest,
            &self.data_dir,
            &plan.storage_roots,
            observer,
        )?;
        self.swap_in(prepared)
    }

    /// Writes the backup of the current state, every group, that a restore starts with.
    fn safety_backup(&self, plan: &RestorePlan, observer: &Observer) -> Result<(), CoreError> {
        let safety = BackupPlan {
            dest: Path::new(&plan.safety_dir)
                .join(backup_file_name(BackupKind::Safety))
                .to_string_lossy()
                .into_owned(),
            kind: BackupKind::Safety,
            groups: BackupGroup::ALL.to_vec(),
            storage_roots: plan.storage_roots.clone(),
            app_version: plan.app_version.clone(),
        };
        self.write_backup(&safety, &AsSafety(observer.clone()))?;
        Ok(())
    }

    /// Closes the live database, swaps the prepared files in and opens the database again,
    /// whatever the outcome (the old files are back when the swap failed).
    fn swap_in(&self, prepared: zl_backup::Prepared) -> Result<BackupRestoreReport, CoreError> {
        let _vault = self
            .saves
            .busy
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut live = self.db();
        *live = Db::open_in_memory()?;
        let outcome = zl_backup::commit(prepared, &self.data_dir);
        *live = Db::open(&self.db_path)?;
        drop(live);
        *self
            .theme_cache
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = None;
        Ok(outcome?)
    }

    /// Whether the weekly backup is turned on (off until the user turns it on).
    pub fn backup_automatic(&self) -> Result<bool, CoreError> {
        Ok(self.db().setting(cfg::SETTING_AUTOMATIC)?.as_deref() == Some("1"))
    }

    /// Turns the weekly backup on or off.
    pub fn set_backup_automatic(&self, on: bool) -> Result<(), CoreError> {
        Ok(self
            .db()
            .set_setting(cfg::SETTING_AUTOMATIC, if on { "1" } else { "0" })?)
    }

    /// The folder the user chose for backups (a path or a SAF tree URI); `None` for the default.
    pub fn backup_folder(&self) -> Result<Option<String>, CoreError> {
        Ok(self
            .db()
            .setting(cfg::SETTING_FOLDER)?
            .filter(|v| !v.is_empty()))
    }

    /// Chooses the folder for backups; `None` goes back to the default.
    pub fn set_backup_folder(&self, folder: Option<&str>) -> Result<(), CoreError> {
        Ok(self
            .db()
            .set_setting(cfg::SETTING_FOLDER, folder.unwrap_or_default())?)
    }
}
