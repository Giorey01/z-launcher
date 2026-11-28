package dev.zlauncher.ui.settings

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.text.format.DateFormat
import android.text.format.Formatter
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Schedule
import dev.zlauncher.R
import dev.zlauncher.backup.BackupItem
import dev.zlauncher.core.nativecore.BackupKind
import dev.zlauncher.core.nativecore.BackupPhase
import java.util.Date

/** Rows of the Backup and restore page (RF-71): make a backup, the folder, the weekly switch and the backups found. */
class BackupRows(private val model: SettingsModel, private val context: Context) {
    /** The state of the page. */
    private val backup = model.backup

    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The rows of the page. */
    fun page(): List<SettingRow> = listOf(createRow(), folderRow(), automaticRow()) + backup.items.map(::itemRow)

    /** Makes a backup; while one runs, shows the stage and a progress bar. */
    private fun createRow(): SettingRow {
        val progress = backup.progress
        val sub = progress?.let { phaseText(it.phase) } ?: s(R.string.st_backup_create_sub)
        val control = progress?.takeIf { it.total > 0 }?.let { Control.Progress(it.done.toFloat() / it.total) } ?: Control.None
        return SettingRow("backup_create", Icons.Rounded.Save, s(R.string.st_backup_create), sub, control, onActivate = backup::askCreate)
    }

    /** The folder backups go to: the default one or the one the user chose; Y goes back to the default. */
    private fun folderRow(): SettingRow {
        val chosen = backup.folder
        val sub = when {
            backup.folderNeeded -> s(R.string.st_backup_folder_needed)
            chosen == null -> s(R.string.st_backup_folder_default)
            else -> s(R.string.st_backup_folder_custom, folderName(chosen))
        }
        return SettingRow(
            "backup_folder", Icons.Rounded.Folder, s(R.string.st_backup_folder), sub, Control.Chevron,
            onSecondary = if (chosen != null) ({ backup.chooseFolder(null) }) else null,
            onActivate = { backup.wantFolder = true },
        )
    }

    /** The weekly backup switch. */
    private fun automaticRow(): SettingRow = SettingRow(
        "backup_auto", Icons.Rounded.Schedule, s(R.string.st_backup_auto), s(R.string.st_backup_auto_sub),
        Control.Switch(backup.automatic) { backup.turnAutomatic(it) },
    )

    /** A backup found in the folder: A asks to restore it. */
    private fun itemRow(item: BackupItem): SettingRow {
        val date = DateFormat.getMediumDateFormat(context).format(Date(item.name.created * MILLIS)) + " " +
            DateFormat.getTimeFormat(context).format(Date(item.name.created * MILLIS))
        val kind = s(kindText(item.name.kind))
        return SettingRow(
            "backup:${item.name.name}", Icons.Rounded.History, date,
            s(R.string.st_backup_item_sub, kind, Formatter.formatShortFileSize(context, item.size)),
            onActivate = { backup.askRestore(item) },
        )
    }

    /** The text of the stage a job is in. */
    private fun phaseText(phase: BackupPhase): String = s(
        when (phase) {
            BackupPhase.DATABASE -> R.string.st_backup_phase_database
            BackupPhase.FILES -> R.string.st_backup_phase_files
            BackupPhase.VERIFY -> R.string.st_backup_phase_verify
            BackupPhase.SAFETY -> R.string.st_backup_phase_safety
            BackupPhase.EXTRACT -> R.string.st_backup_phase_extract
            BackupPhase.REMAP -> R.string.st_backup_phase_remap
            BackupPhase.SWAP -> R.string.st_backup_phase_swap
        },
    )

    /** A name for a SAF folder: the last part of its document id. */
    private fun folderName(chosen: String): String =
        if (chosen.startsWith("content://")) {
            DocumentsContract.getTreeDocumentId(Uri.parse(chosen)).substringAfterLast(':').ifEmpty { chosen }
        } else {
            chosen
        }
}

/** Milliseconds in a second. */
private const val MILLIS = 1000L

/** The string of a backup kind. */
fun kindText(kind: BackupKind): Int = when (kind) {
    BackupKind.MANUAL -> R.string.st_backup_kind_manual
    BackupKind.AUTOMATIC -> R.string.st_backup_kind_automatic
    BackupKind.SAFETY -> R.string.st_backup_kind_safety
}
