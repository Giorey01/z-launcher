package dev.zlauncher.ui.settings

import android.content.Context
import android.content.Intent
import android.text.format.DateFormat
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.BackupGroup
import dev.zlauncher.core.nativecore.BackupInfo
import dev.zlauncher.core.nativecore.BackupRestoreReport
import dev.zlauncher.core.nativecore.BackupUnmappedKind
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.DialogButtons
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme
import java.util.Date
import kotlin.system.exitProcess

/** Opens the folder picker when the model asks for one and hands the folder back, with the grant kept. */
@Composable
fun BackupPickerEffect(model: BackupModel) {
    val context = LocalContext.current
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            context.contentResolver.takePersistableUriPermission(uri, flags)
            model.chooseFolder(uri.toString())
        }
    }
    LaunchedEffect(model.wantFolder) {
        if (model.wantFolder) {
            model.wantFolder = false
            picker.launch(null)
        }
    }
}

/** The question or the result of the Backup and restore page, drawn over the screen; B closes it (see [SettingsModel.closeEditor]). */
@Composable
fun BackupDialogs(model: BackupModel) {
    when (val open = model.dialog) {
        is BackupDialog.Create -> CreateDialog(model, open)
        is BackupDialog.ConfirmRestore -> ConfirmDialog(model, open)
        is BackupDialog.Done -> DoneDialog(model, open)
        null -> if (model.running) ProgressDialog(model)
    }
}

/** Which optional parts the new backup holds. */
@Composable
private fun CreateDialog(model: BackupModel, open: BackupDialog.Create) {
    val theme = LocalZTheme.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val on = stringResource(R.string.st_backup_on)
    val off = stringResource(R.string.st_backup_off)
    PodDialog(stringResource(R.string.st_backup_create), { model.dismiss() }) {
        Text(stringResource(R.string.st_backup_contents), color = theme.textSecondary, fontSize = 15.sp)
        val wide = Modifier.fillMaxWidth()
        val saves = stringResource(R.string.st_backup_group_saves, if (open.saves) on else off)
        val media = stringResource(R.string.st_backup_group_media, if (open.media) on else off)
        PadButton(saves, { model.toggle(BackupGroup.SAVES) }, wide.focusRequester(first))
        PadButton(media, { model.toggle(BackupGroup.MEDIA) }, wide)
        Text(stringResource(R.string.st_backup_secrets_note), color = theme.textSecondary, fontSize = 14.sp)
        DialogButtons(stringResource(R.string.st_backup_create_action), model::create) { model.dismiss() }
    }
}

/** The pad-native confirmation before a restore: what the backup is and that the current state is saved first. */
@Composable
private fun ConfirmDialog(model: BackupModel, open: BackupDialog.ConfirmRestore) {
    val theme = LocalZTheme.current
    PodDialog(stringResource(R.string.st_restore_title), { model.dismiss() }, maxWidth = 560.dp) {
        Text(describe(LocalContext.current, open.info), color = theme.textPrimary, fontSize = 15.sp)
        Text(stringResource(R.string.st_restore_warning), color = theme.textSecondary, fontSize = 14.sp)
        DialogButtons(stringResource(R.string.st_restore_action), model::restore) { model.dismiss() }
    }
}

/** What a backup says about itself, as lines of text. */
private fun describe(context: Context, info: BackupInfo): String {
    val date = Date(info.created * MILLIS)
    val madeOn = DateFormat.getMediumDateFormat(context).format(date) + " " + DateFormat.getTimeFormat(context).format(date)
    val groups = info.groups.joinToString(", ") { context.getString(groupText(it)) }
    return listOf(
        context.getString(R.string.st_restore_made, madeOn),
        context.getString(R.string.st_restore_version, info.appVersion, info.schemaVersion.toInt()),
        context.getString(R.string.st_restore_groups, groups.ifEmpty { context.getString(R.string.st_restore_groups_none) }),
    ).joinToString("\n")
}

/** The string of an optional part. */
private fun groupText(group: BackupGroup): Int =
    if (group == BackupGroup.SAVES) R.string.st_backup_part_saves else R.string.st_backup_part_media

/** The running job: its stage and a way to stop it. */
@Composable
private fun ProgressDialog(model: BackupModel) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    PodDialog(stringResource(R.string.st_backup_working), { model.dismiss() }) {
        val p = model.progress
        val percent = if (p != null && p.total > 0) " ${p.done * PERCENT / p.total}%" else ""
        Text(stringResource(R.string.st_backup_working_sub) + percent, color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
        PadButton(stringResource(R.string.cancel), { model.dismiss() }, Modifier.focusRequester(first))
    }
}

/** The end of a job; after a restore the app restarts to show the restored state. */
@Composable
private fun DoneDialog(model: BackupModel, open: BackupDialog.Done) {
    val context = LocalContext.current
    val theme = LocalZTheme.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val close = { model.dismiss(); if (open.restart) restartApp(context) }
    PodDialog(stringResource(R.string.st_backup), { close() }, maxWidth = 560.dp) {
        Text(formatUiMessage(context, open.message), color = theme.textPrimary, fontSize = 15.sp)
        open.report?.let { Text(reportText(context, it), color = theme.textSecondary, fontSize = 14.sp) }
        PadButton(stringResource(if (open.restart) R.string.st_restore_restart else R.string.st_backup_ok), { close() }, Modifier.focusRequester(first))
    }
}

/** What a restore could not do and what the user must do next. */
private fun reportText(context: Context, report: BackupRestoreReport): String {
    val lines = mutableListOf<String>()
    for (lost in report.unmapped) {
        val id = if (lost.kind == BackupUnmappedKind.ROM_FOLDER) R.string.st_restore_unmapped_roms else R.string.st_restore_unmapped_saves
        lines += context.getString(id, lost.path)
    }
    if (report.vaultDropped) lines += context.getString(R.string.st_restore_vault_dropped)
    lines += context.getString(R.string.st_restore_keys)
    return lines.joinToString("\n")
}

/** Starts the app again from scratch: the core opened the restored database, but the screens hold the old state. */
private fun restartApp(context: Context) {
    context.packageManager.getLaunchIntentForPackage(context.packageName)?.let {
        context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK))
    }
    exitProcess(0)
}

/** Milliseconds in a second. */
private const val MILLIS = 1000L

/** For percentages. */
private const val PERCENT = 100
