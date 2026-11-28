//! The backup half of the [`Core`] object (RF-71): make a backup, read one, restore one, the
//! file names, thinning and schedule of a backup folder, and the two choices the user makes
//! (weekly backup, folder). Progress is an event with a phase and byte counts, never a sentence;
//! failures are `CoreError::Backup` with a code.

use std::sync::Arc;

use zl_core as core;

use crate::core_object::Core;
use crate::error::CoreError;

/// Result of a core call.
type Res<T> = Result<T, CoreError>;

mirror_enum! {
    /// Why a backup was made.
    BackupKind <=> core::BackupKind { Manual, Automatic, Safety }
}
mirror_enum! {
    /// An optional part of a backup.
    BackupGroup <=> core::BackupGroup { Saves, Media }
}
mirror_enum! {
    /// The stage of a backup or a restore.
    BackupPhase <=> core::BackupPhase {
        Database, Files, Verify, Safety, Extract, Remap, Swap
    }
}
mirror_enum! {
    /// What a folder the restore could not place was.
    BackupUnmappedKind <=> core::BackupUnmappedKind { RomFolder, SaveFolder }
}
mirror_record! {
    /// What a backup is made of and where it goes.
    BackupPlan <=> core::BackupPlan {
        /// The ZIP to write.
        plain dest: String,
        /// Why the backup is made.
        plain kind: BackupKind,
        /// The optional parts to include.
        list groups: BackupGroup,
        /// The storage roots of this device.
        plain storage_roots: Vec<String>,
        /// Version of the running app.
        plain app_version: String,
    }
}
mirror_record! {
    /// What a restore starts from.
    RestorePlan <=> core::RestorePlan {
        /// The ZIP to restore.
        plain archive: String,
        /// Folder where the safety backup is written.
        plain safety_dir: String,
        /// The storage roots of this device.
        plain storage_roots: Vec<String>,
        /// Version of the running app.
        plain app_version: String,
    }
}
mirror_record! {
    /// A backup that was written.
    BackupSummary <=> core::BackupSummary {
        /// Files in the ZIP.
        plain entries: u32,
        /// Size of the ZIP in bytes.
        plain bytes: u64,
        /// Schema of the database in it.
        plain schema_version: u32,
    }
}
mirror_record! {
    /// What a backup says about itself.
    BackupInfo <=> core::BackupInfo {
        /// Why it was made.
        plain kind: BackupKind,
        /// Version of the app that made it.
        plain app_version: String,
        /// Unix seconds.
        plain created: i64,
        /// Schema of its database.
        plain schema_version: u32,
        /// The optional parts it holds.
        list groups: BackupGroup,
        /// Files in it.
        plain entries: u32,
        /// Bytes of its content.
        plain bytes: u64,
    }
}
mirror_record! {
    /// A backup file known by its name.
    BackupName <=> core::BackupName {
        /// The file name.
        plain name: String,
        /// Why it was made.
        plain kind: BackupKind,
        /// Unix seconds, from the name.
        plain created: i64,
    }
}
mirror_record! {
    /// A folder the restore could not place on this device.
    BackupUnmapped <=> core::BackupUnmapped {
        /// What the folder was.
        plain kind: BackupUnmappedKind,
        /// Its path in the backup.
        plain path: String,
    }
}
mirror_record! {
    /// What a restore did.
    BackupRestoreReport <=> core::BackupRestoreReport {
        /// App version that made the backup.
        plain app_version: String,
        /// Unix seconds when the backup was made.
        plain created: i64,
        /// Schema of the database in the backup.
        plain from_schema: u32,
        /// Stored paths rewritten.
        plain paths_changed: u64,
        /// Folders that could not be placed.
        list unmapped: BackupUnmapped,
        /// The vault versions were dropped because the backup has no vault files.
        plain vault_dropped: bool,
    }
}

/// Told how a backup or a restore goes, implemented in Kotlin; it can stop the work.
#[uniffi::export(with_foreign)]
pub trait BackupListener: Send + Sync {
    /// `done` bytes of `total` (0 when not known) in `phase`, at most every 256 KB and at the
    /// end of a phase.
    fn on_progress(&self, phase: BackupPhase, done: u64, total: u64);
    /// Whether the user asked to stop.
    fn is_cancelled(&self) -> bool;
}

/// Adapts the foreign listener to the core's observer.
struct Bridge(Arc<dyn BackupListener>);

impl core::BackupObserve for Bridge {
    /// Forwards to Kotlin.
    fn on_progress(&self, progress: core::BackupProgress) {
        self.0
            .on_progress(progress.phase.into(), progress.done, progress.total);
    }

    /// Asks Kotlin.
    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

/// The observer for `listener`.
fn observer(listener: Arc<dyn BackupListener>) -> core::BackupObserver {
    Arc::new(Bridge(listener))
}

#[uniffi::export]
impl Core {
    /// Writes the backup of `plan`.
    pub fn create_backup(
        &self,
        plan: BackupPlan,
        listener: Arc<dyn BackupListener>,
    ) -> Res<BackupSummary> {
        Ok(self
            .service()
            .create_backup(&plan.into(), &observer(listener))?
            .into())
    }

    /// What the backup at `path` says about itself; fails for a file that is not a backup and for
    /// a newer format. Reads only the manifest.
    pub fn inspect_backup(&self, path: String) -> Res<BackupInfo> {
        Ok(self.service().inspect_backup(&path)?.into())
    }

    /// Restores the backup of `plan`, with a safety backup first. The app must reload everything
    /// when it returns.
    pub fn restore_backup(
        &self,
        plan: RestorePlan,
        listener: Arc<dyn BackupListener>,
    ) -> Res<BackupRestoreReport> {
        Ok(self
            .service()
            .restore_backup(&plan.into(), &observer(listener))?
            .into())
    }

    /// Whether the weekly backup is on.
    pub fn backup_automatic(&self) -> Res<bool> {
        Ok(self.service().backup_automatic()?)
    }

    /// Turns the weekly backup on or off.
    pub fn set_backup_automatic(&self, on: bool) -> Res<()> {
        Ok(self.service().set_backup_automatic(on)?)
    }

    /// The folder chosen for backups (a path or a SAF tree URI); `None` is the default one.
    pub fn backup_folder(&self) -> Res<Option<String>> {
        Ok(self.service().backup_folder()?)
    }

    /// Chooses the folder for backups; `None` goes back to the default.
    pub fn set_backup_folder(&self, folder: Option<String>) -> Res<()> {
        Ok(self.service().set_backup_folder(folder.as_deref())?)
    }
}

/// The file name of a backup of `kind` made now.
#[uniffi::export]
pub fn backup_file_name(kind: BackupKind) -> String {
    core::backup_file_name(kind.into())
}

/// The backups among `names` (a folder listing), newest first; other files are left out.
#[uniffi::export]
pub fn list_backups(names: Vec<String>) -> Vec<BackupName> {
    core::list_backups(&names)
        .into_iter()
        .map(Into::into)
        .collect()
}

/// The names to delete so only the newest automatic and safety backups stay.
#[uniffi::export]
pub fn backups_to_delete(names: Vec<String>) -> Vec<String> {
    core::backups_to_delete(&names)
}

/// Whether the weekly backup is due, given the names in the backup folder.
#[uniffi::export]
pub fn backup_is_due(names: Vec<String>) -> bool {
    core::backup_is_due(&names)
}

/// The folder of backups on shared storage when the user chose none, relative to its root.
#[uniffi::export]
pub fn default_backup_dir() -> String {
    zl_config::backup::DEFAULT_DIR.to_string()
}
