package dev.zlauncher.pods.builtin.saves

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SaveEmulator
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.core.nativecore.ScopeRef
import dev.zlauncher.core.nativecore.pathOfSafTree
import dev.zlauncher.storage.Storage
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.DialogButtons
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme

/** What the pickers of the dialogs were asked for. */
private class Pickers(
    /** Opens the folder picker for an emulator. */
    val folder: (String) -> Unit,
    /** Opens the picker of a ZIP, for a scope or (`null`) the scope its manifest names. */
    val zip: (ScopeRef?) -> Unit,
    /** Opens the picker of a single file for a scope. */
    val file: (ScopeRef) -> Unit,
)

/** The dialog over the saves screens, if one is open: it draws in the screen's own window (pad-native). */
@Composable
fun SavesDialogs(state: SavesState) {
    val pickers = rememberPickers(state)
    when (val d = state.dialog) {
        is SavesDialog.Versions -> state.find(d.scope)?.let { VersionsDialog(state, it, pickers) }
        is SavesDialog.Version -> VersionDialog(state, d)
        is SavesDialog.ConfirmRestore -> ConfirmDialog(
            title = stringResource(R.string.saves_restore_title),
            body = stringResource(R.string.saves_restore_body),
            confirm = stringResource(R.string.saves_restore),
            onConfirm = { state.restore(d.id); state.dialog = null },
            onCancel = { state.dialog = SavesDialog.Version(d.scope, d.id) },
        )
        is SavesDialog.ConfirmDelete -> ConfirmDialog(
            title = stringResource(R.string.saves_delete_title),
            body = stringResource(R.string.saves_delete_body),
            confirm = stringResource(R.string.saves_delete),
            onConfirm = { state.delete(d.id); state.dialog = SavesDialog.Versions(d.scope) },
            onCancel = { state.dialog = SavesDialog.Version(d.scope, d.id) },
        )
        is SavesDialog.Unreachable -> UnreachableDialog(state, d.emulator, pickers)
        null -> Unit
    }
}

/** The launchers of the system pickers, wired to [state]. */
@Composable
private fun rememberPickers(state: SavesState): Pickers {
    var emulator by remember { mutableStateOf("") }
    var target by remember { mutableStateOf<ScopeRef?>(null) }
    val context = LocalContext.current
    val tree = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        uri?.let { pathOfSafTree(it.toString()) }?.let { state.setFolder(emulator, it) }
    }
    val zip = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let { context.contentResolver.openInputStream(it) }?.let { state.importZip(it, target) }
    }
    val file = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val ref = target
        val input = uri?.let { context.contentResolver.openInputStream(it) }
        if (uri != null && input != null && ref != null) state.importFile(input, uri.lastPathSegment ?: "import", ref)
    }
    return Pickers(
        folder = { emulator = it; tree.launch(null as Uri?) },
        zip = { target = it; zip.launch(arrayOf("application/zip", "application/octet-stream")) },
        file = { target = it; file.launch(arrayOf("*/*")) },
    )
}

/** A question with a confirm button; the confirm one takes the focus. */
@Composable
private fun ConfirmDialog(title: String, body: String, confirm: String, onConfirm: () -> Unit, onCancel: () -> Unit) {
    PodDialog(title, onCancel) {
        Text(body, color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
        DialogButtons(confirm, onConfirm, onCancel)
    }
}

/** The versions of a scope, newest first, and the ways to add one. */
@Composable
private fun VersionsDialog(state: SavesState, scope: SaveScope, pickers: Pickers) {
    val theme = LocalZTheme.current
    val first = remember { FocusRequester() }
    LaunchedEffect(scope.versions.size) { runCatching { first.requestFocus() } }
    PodDialog(scope.emulatorName + " · " + scope.label, { state.dialog = null }, maxWidth = 560.dp) {
        val wide = Modifier.fillMaxWidth()
        if (scope.versions.isEmpty()) Text(stringResource(R.string.saves_no_versions), color = theme.textSecondary, fontSize = 15.sp)
        scope.versions.forEachIndexed { i, v ->
            val reason = stringResource(reasonRes(v.reason))
            val pin = if (v.pinned) " · " + stringResource(R.string.saves_pinned) else ""
            val text = formatMoment(v.createdAt) + " · " + reason + pin + (v.label?.let { " · $it" } ?: "") + " · " + formatSize(v.size.toLong())
            PadButton(text, { state.dialog = SavesDialog.Version(scope.scope, v.id) }, if (i == 0) wide.focusRequester(first) else wide)
        }
        PadButton(stringResource(R.string.saves_import_zip), { pickers.zip(scope.scope) }, wide)
        PadButton(stringResource(R.string.saves_import_file), { pickers.file(scope.scope) }, wide)
        PadButton(stringResource(R.string.saves_close), { state.dialog = null }, wide)
    }
}

/** What can be done with one version. */
@Composable
private fun VersionDialog(state: SavesState, d: SavesDialog.Version) {
    val version = state.find(d.scope)?.versions?.firstOrNull { it.id == d.id }
    val back = { state.dialog = SavesDialog.Versions(d.scope) }
    if (version == null) {
        back()
        return
    }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    PodDialog(formatMoment(version.createdAt) + " · " + stringResource(reasonRes(version.reason)), back, maxWidth = 480.dp) {
        val wide = Modifier.fillMaxWidth()
        PadButton(stringResource(R.string.saves_restore), { state.dialog = SavesDialog.ConfirmRestore(d.scope, d.id) }, wide.focusRequester(first))
        PadButton(stringResource(if (version.pinned) R.string.saves_unpin else R.string.saves_pin), { state.pin(d.id, !version.pinned) }, wide)
        PadButton(stringResource(R.string.saves_export_zip), { state.exportZip(d.id) }, wide)
        PadButton(stringResource(R.string.saves_export_raw), { state.exportRaw(d.id) }, wide)
        PadButton(stringResource(R.string.saves_delete), { state.dialog = SavesDialog.ConfirmDelete(d.scope, d.id) }, wide)
        PadButton(stringResource(R.string.saves_close), back, wide)
    }
}

/** Why an emulator's saves cannot be reached and the one thing to do about it, plus the folder choice. */
@Composable
private fun UnreachableDialog(state: SavesState, emulator: SaveEmulator, pickers: Pickers) {
    val context = LocalContext.current
    val app = state.application()
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val close = { state.dialog = null }
    PodDialog(emulator.name, close, maxWidth = 520.dp) {
        Text(stringResource(reachRes(emulator.reach), emulator.name), color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
        emulator.base?.let { Text(stringResource(R.string.saves_folder_set, it), color = LocalZTheme.current.textSecondary, fontSize = 13.sp) }
        val wide = Modifier.fillMaxWidth()
        val main = wide.focusRequester(first)
        when (emulator.reach) {
            "NEEDS_ALL_FILES" -> PadButton(
                stringResource(R.string.saves_grant_files),
                { context.startActivity(Storage.allFilesSettingsIntent(context)); close() },
                main,
            )
            "SHIZUKU_NO_PERMISSION" -> PadButton(
                stringResource(R.string.saves_request_shizuku),
                { app.shizuku.requestPermission { state.reload() }; close() },
                main,
            )
            "SHIZUKU_NOT_INSTALLED", "SHIZUKU_NOT_RUNNING" -> PadButton(
                stringResource(R.string.saves_open_shizuku),
                { openShizuku(context); close() },
                main,
            )
            else -> PadButton(stringResource(R.string.saves_choose_folder), { pickers.folder(emulator.id) }, main)
        }
        if (emulator.reach != "FOLDER_NOT_FOUND") PadButton(stringResource(R.string.saves_choose_folder), { pickers.folder(emulator.id) }, wide)
        if (emulator.userFolder) PadButton(stringResource(R.string.saves_clear_folder), { state.setFolder(emulator.id, null); close() }, wide)
        PadButton(stringResource(R.string.saves_close), close, wide)
    }
}

/** Opens the Shizuku app (its store page when it is not installed). */
private fun openShizuku(context: android.content.Context) {
    val launch = context.packageManager.getLaunchIntentForPackage(SHIZUKU_PACKAGE)
    val intent = launch ?: Intent(Intent.ACTION_VIEW, Uri.parse("https://shizuku.rikka.app/download/"))
    runCatching { context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}

/** Package of the Shizuku app. */
private const val SHIZUKU_PACKAGE = "moe.shizuku.privileged.api"
