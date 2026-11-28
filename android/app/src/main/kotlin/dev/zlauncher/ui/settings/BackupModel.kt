package dev.zlauncher.ui.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.backup.BackupFolderNeeded
import dev.zlauncher.backup.BackupItem
import dev.zlauncher.backup.BackupManager
import dev.zlauncher.backup.BackupProgressUi
import dev.zlauncher.backup.backupMessage
import dev.zlauncher.core.nativecore.BackupGroup
import dev.zlauncher.core.nativecore.BackupInfo
import dev.zlauncher.core.nativecore.BackupKind
import dev.zlauncher.core.nativecore.BackupRestoreReport
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.storage.Storage
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch

/** What the backup page asks the user, at most one at a time. */
sealed interface BackupDialog {
    /** Which optional parts the new backup holds. */
    data class Create(
        /** Include the files of the saves vault. */
        val saves: Boolean,
        /** Include the downloaded art. */
        val media: Boolean,
    ) : BackupDialog

    /** The user must confirm restoring [item], which says [info] about itself. */
    data class ConfirmRestore(
        /** The backup. */
        val item: BackupItem,
        /** What it says about itself. */
        val info: BackupInfo,
    ) : BackupDialog

    /** The end of a job: a message, and for a restore the report and the need to restart. */
    data class Done(
        /** What happened. */
        val message: UiMessage,
        /** What a restore did, `null` for anything else. */
        val report: BackupRestoreReport? = null,
        /** The app must restart to show the restored state. */
        val restart: Boolean = false,
    ) : BackupDialog
}

/**
 * The state of the Backup and restore page (RF-71): the backups in the folder, the weekly switch, the job running with its
 * progress, and the dialogs. The work is the core's, through [BackupManager].
 */
class BackupModel(private val app: AppViewModel) {
    /** The work on the storage. */
    private val manager by lazy { BackupManager(app.zl, app.zl.core) }

    /** The backups in the folder, newest first. */
    var items by mutableStateOf<List<BackupItem>>(emptyList())
        private set

    /** Whether the weekly backup is on. */
    var automatic by mutableStateOf(false)
        private set

    /** The folder the user chose, `null` for the default one. */
    var folder by mutableStateOf<String?>(null)
        private set

    /** The default folder cannot be written yet (no all-files access and no chosen folder). */
    var folderNeeded by mutableStateOf(false)
        private set

    /** The job running, `null` when none. */
    var progress by mutableStateOf<BackupProgressUi?>(null)
        private set

    /** The question or result on screen. */
    var dialog by mutableStateOf<BackupDialog?>(null)
        private set

    /** Set to ask the screen to open the folder picker. */
    var wantFolder by mutableStateOf(false)

    /** Counts changes, so the list of rows is built again. */
    var revision by mutableIntStateOf(0)
        private set

    /** The running job, to stop it. */
    private var job: Job? = null

    /** Whether a backup or a restore is running. */
    val running: Boolean get() = job?.isActive == true

    /** Reads the folder, the switch and the backups again. */
    fun refresh() {
        app.viewModelScope.launch {
            try {
                automatic = app.zl.core.call { it.backupAutomatic() }
                folder = manager.chosenFolder()
                folderNeeded = folder == null && !Storage.hasAllFilesAccess()
                items = if (folderNeeded) emptyList() else manager.list()
            } catch (e: CoreException) {
                items = emptyList()
                app.message = e.backupText()
            }
            revision++
        }
    }

    /** Opens the question of what the new backup holds. */
    fun askCreate() {
        if (!running) dialog = BackupDialog.Create(saves = false, media = false)
    }

    /** Flips an optional part in the open [BackupDialog.Create]. */
    fun toggle(group: BackupGroup) {
        val open = dialog as? BackupDialog.Create ?: return
        dialog = if (group == BackupGroup.SAVES) open.copy(saves = !open.saves) else open.copy(media = !open.media)
    }

    /** Closes the dialog, or stops the job when one is running. Returns whether anything was closed. */
    fun dismiss(): Boolean {
        if (running) job?.cancel()
        val open = dialog != null
        dialog = null
        return open
    }

    /** Makes the backup the open [BackupDialog.Create] describes. */
    fun create() {
        val open = dialog as? BackupDialog.Create ?: return
        val groups = listOfNotNull(BackupGroup.SAVES.takeIf { open.saves }, BackupGroup.MEDIA.takeIf { open.media })
        dialog = null
        run {
            val (name, summary) = manager.create(BackupKind.MANUAL, groups, it) { p -> progress = p }
            val size = android.text.format.Formatter.formatShortFileSize(app.zl, summary.bytes.toLong())
            BackupDialog.Done(UiMessage(R.string.st_backup_done, listOf(name, size)))
        }
    }

    /** Reads [item]'s manifest and asks for the confirmation, or says why it cannot be restored. */
    fun askRestore(item: BackupItem) {
        if (running) return
        app.viewModelScope.launch {
            dialog = try {
                BackupDialog.ConfirmRestore(item, manager.inspect(item.name.name))
            } catch (e: CoreException) {
                BackupDialog.Done(e.backupText())
            }
        }
    }

    /** Restores the backup of the open [BackupDialog.ConfirmRestore]. */
    fun restore() {
        val open = dialog as? BackupDialog.ConfirmRestore ?: return
        dialog = null
        run {
            val report = manager.restore(open.item.name.name, it) { p -> progress = p }
            BackupDialog.Done(UiMessage(R.string.st_restore_done), report, restart = true)
        }
    }

    /** Runs [job] with the progress shown; its result, or the error as a message, goes on screen. */
    private fun run(job: suspend (Job) -> BackupDialog) {
        val started = app.viewModelScope.launch {
            val self = checkNotNull(kotlin.coroutines.coroutineContext[Job])
            dialog = runCatching { job(self) }.getOrElse { BackupDialog.Done(failure(it)) }
            progress = null
            refresh()
        }
        this.job = started
    }

    /** The message for what stopped a job: a core error, a missing folder, a full disk or a stop. */
    private fun failure(error: Throwable): UiMessage = when (error) {
        is CoreException -> error.backupText()
        is BackupFolderNeeded -> UiMessage(R.string.msg_backup_folder_needed)
        is java.io.IOException -> UiMessage(R.string.msg_backup_no_space)
        is kotlinx.coroutines.CancellationException -> UiMessage(R.string.msg_backup_cancelled)
        else -> UiMessage(R.string.msg_backup_failed, listOf(error.javaClass.simpleName))
    }

    /** The message of a core error: a backup code, or the generic one for the others. */
    private fun CoreException.backupText(): UiMessage =
        if (this is CoreException.Backup) backupMessage(code, subject) else UiMessage(R.string.msg_backup_failed, listOf(message.orEmpty()))

    /** Turns the weekly backup on or off. */
    fun turnAutomatic(on: Boolean) {
        app.viewModelScope.launch {
            runCatching { app.zl.core.call { it.setBackupAutomatic(on) } }
            refresh()
        }
    }

    /** Uses the SAF folder [uri] for backups, or the default folder with `null`. */
    fun chooseFolder(uri: String?) {
        app.viewModelScope.launch {
            runCatching { app.zl.core.call { it.setBackupFolder(uri) } }
            refresh()
        }
    }
}
