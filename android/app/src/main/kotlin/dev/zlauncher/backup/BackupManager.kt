package dev.zlauncher.backup

import android.content.Context
import android.os.Build
import android.os.Environment
import android.os.storage.StorageManager
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.BackupGroup
import dev.zlauncher.core.nativecore.BackupInfo
import dev.zlauncher.core.nativecore.BackupKind
import dev.zlauncher.core.nativecore.BackupListener
import dev.zlauncher.core.nativecore.BackupName
import dev.zlauncher.core.nativecore.BackupPhase
import dev.zlauncher.core.nativecore.BackupPlan
import dev.zlauncher.core.nativecore.BackupRestoreReport
import dev.zlauncher.core.nativecore.BackupSummary
import dev.zlauncher.core.nativecore.RestorePlan
import dev.zlauncher.core.nativecore.backupFileName
import dev.zlauncher.core.nativecore.backupIsDue
import dev.zlauncher.core.nativecore.backupsToDelete
import dev.zlauncher.core.nativecore.defaultBackupDir
import dev.zlauncher.core.nativecore.listBackups
import dev.zlauncher.storage.Storage
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.withContext

/** How far a backup or a restore has got: the [phase] and the bytes of it done (`total` 0 when unknown). */
data class BackupProgressUi(
    /** The stage. */
    val phase: BackupPhase,
    /** Bytes done in this stage. */
    val done: Long,
    /** Bytes of this stage, 0 when not known. */
    val total: Long,
)

/** The backup folder cannot be written until the user grants all-files access or picks a folder. */
class BackupFolderNeeded : Exception("no writable backup folder")

/** A backup in the folder, with what its name says. */
data class BackupItem(
    /** What the name says. */
    val name: BackupName,
    /** Size of the file in bytes. */
    val size: Long,
)

/**
 * Backups on this device: where they are kept (the default folder, or the SAF folder the user picked), making one,
 * listing them, restoring one and the weekly schedule. The work on the files and the database is the core's; this
 * class only reaches the storage Android controls and tells the core the roots of this device.
 */
class BackupManager(private val context: Context, private val core: CoreProvider) {
    /** Where files are copied to and from when the folder is a SAF one. */
    private val work = File(context.cacheDir, "backup-work")

    /** The storage roots of this device: the internal storage and every other mounted volume. */
    fun storageRoots(): List<String> {
        val roots = mutableListOf(Environment.getExternalStorageDirectory().absolutePath)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            context.getSystemService(StorageManager::class.java).storageVolumes
                .filter { !it.isPrimary }
                .mapNotNull { it.directory?.absolutePath }
                .forEach { roots += it }
        }
        return roots
    }

    /** The version of the app, written in every backup. */
    private fun appVersion(): String = context.packageManager.getPackageInfo(context.packageName, 0).versionName.orEmpty()

    /** The folder the user chose (a path or a tree URI), `null` for the default one. */
    suspend fun chosenFolder(): String? = core.call { it.backupFolder() }

    /** The store the backups go to; throws [BackupFolderNeeded] when the default folder cannot be written. */
    suspend fun store(): BackupStore {
        val chosen = chosenFolder()
        return when {
            chosen != null && chosen.startsWith("content://") -> SafStore(context, chosen)
            chosen != null -> FolderStore(File(chosen))
            Storage.hasAllFilesAccess() -> FolderStore(File(Environment.getExternalStorageDirectory(), defaultBackupDir()))
            else -> throw BackupFolderNeeded()
        }
    }

    /** The backups in the folder, newest first; files that are not backups are left out. */
    suspend fun list(): List<BackupItem> = withContext(Dispatchers.IO) {
        val files = store().list()
        listBackups(files.map { it.name }).map { name -> BackupItem(name, files.first { it.name == name.name }.size) }
    }

    /** A listener that reports to [onProgress] and stops when [job] ends. */
    private fun listener(job: Job, onProgress: (BackupProgressUi) -> Unit) = object : BackupListener {
        override fun onProgress(phase: BackupPhase, done: ULong, total: ULong) =
            onProgress(BackupProgressUi(phase, done.toLong(), total.toLong()))

        override fun isCancelled(): Boolean = !job.isActive
    }

    /** Makes a backup of [kind] with the optional [groups], then thins the old ones. Returns the file name. */
    suspend fun create(kind: BackupKind, groups: List<BackupGroup>, job: Job, onProgress: (BackupProgressUi) -> Unit): Pair<String, BackupSummary> =
        withContext(Dispatchers.IO) {
            val store = store()
            val name = backupFileName(kind)
            val target = File(store.directory ?: work, name)
            target.parentFile?.mkdirs()
            val plan = BackupPlan(target.absolutePath, kind, groups, storageRoots(), appVersion())
            val summary = core.call { it.createBackup(plan, listener(job, onProgress)) }
            if (store.directory == null) {
                store.put(target, name)
                target.delete()
            }
            thin(store)
            name to summary
        }

    /** Deletes the automatic and safety backups past the number kept. */
    private fun thin(store: BackupStore) {
        backupsToDelete(store.list().map { it.name }).forEach(store::delete)
    }

    /** What the backup [name] says about itself; throws a core error for a file that is not a backup or is too new. */
    suspend fun inspect(name: String): BackupInfo = withContext(Dispatchers.IO) {
        val file = store().localCopy(name, work)
        try {
            core.call { it.inspectBackup(file.absolutePath) }
        } finally {
            if (store().directory == null) file.delete()
        }
    }

    /** Restores the backup [name], after a safety backup that is kept in the folder. */
    suspend fun restore(name: String, job: Job, onProgress: (BackupProgressUi) -> Unit): BackupRestoreReport =
        withContext(Dispatchers.IO) {
            val store = store()
            val file = store.localCopy(name, work)
            val safety = store.directory ?: File(work, "safety")
            val plan = RestorePlan(file.absolutePath, safety.absolutePath, storageRoots(), appVersion())
            try {
                core.call { it.restoreBackup(plan, listener(job, onProgress)) }
            } finally {
                if (store.directory == null) {
                    file.delete()
                    keepSafetyCopies(store, safety)
                }
            }
        }

    /** Moves the safety backups the core wrote in [safety] into the SAF folder, then thins them. */
    private fun keepSafetyCopies(store: BackupStore, safety: File) {
        safety.listFiles()?.forEach { copy ->
            runCatching { store.put(copy, copy.name) }
            copy.delete()
        }
        thin(store)
    }

    /** Makes the weekly backup when it is on and due. Never throws: a failed backup is tried again at the next start. */
    suspend fun runIfDue() {
        runCatching {
            if (!core.call { it.backupAutomatic() }) return
            val names = store().list().map { it.name }
            if (backupIsDue(names)) create(BackupKind.AUTOMATIC, emptyList(), Job()) {}
        }
    }
}
