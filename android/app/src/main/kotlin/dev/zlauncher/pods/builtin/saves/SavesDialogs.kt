package dev.zlauncher.pods.builtin.saves

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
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
import dev.zlauncher.saves.shizuku.openShizukuApp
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
        is SavesDialog.Version -> VersionDialog(state, d)
        is SavesDialog.Current -> ConfirmDialog(
            title = state.find(d.scope)?.let { scopeName(it) }.orEmpty(),
            body = stringResource(R.string.saves_current_body),
            confirm = stringResource(R.string.saves_copy_now),
            onConfirm = { state.saveNow(d.scope); state.dialog = null },
            onCancel = { state.dialog = null },
        )
        is SavesDialog.Apply -> ConfirmDialog(
            title = stringResource(R.string.saves_apply_title),
            body = restoreBody(state.find(d.scope), R.string.saves_apply_body),
            confirm = stringResource(R.string.saves_apply_now),
            onConfirm = { state.restore(d.id); state.dialog = null },
            onCancel = { state.dialog = null },
        )
        is SavesDialog.ConfirmDelete -> ConfirmDialog(
            title = stringResource(R.string.saves_delete_title),
            body = stringResource(R.string.saves_delete_body),
            confirm = stringResource(R.string.saves_delete),
            onConfirm = { state.delete(d.id); state.dialog = null },
            onCancel = { state.dialog = SavesDialog.Version(d.scope, d.id) },
        )
        is SavesDialog.PickScope -> PickScopeDialog(state, d.importing)
        is SavesDialog.ImportKind -> ImportKindDialog(state, d.scope, pickers)
        is SavesDialog.Unreachable -> UnreachableDialog(state, d.emulator, pickers)
        SavesDialog.Settings -> SettingsDialog(state, pickers)
        null -> Unit
    }
}

/** The text that asks before the emulator's files are replaced; a shared place says it takes the other games back too. */
@Composable
private fun restoreBody(scope: SaveScope?, body: Int): String {
    val text = stringResource(body)
    return if (scope?.kind == SHARED) text + "\n\n" + stringResource(R.string.saves_shared_warning) else text
}

/** The places of the game, to choose the one to export or import into. */
@Composable
private fun PickScopeDialog(state: SavesState, importing: Boolean) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val close = { state.dialog = null }
    PodDialog(stringResource(if (importing) R.string.saves_import_where else R.string.saves_export_what), close) {
        val wide = Modifier.fillMaxWidth()
        visibleScopes(state.game?.scopes.orEmpty()).forEachIndexed { i, s ->
            PadButton(scopeName(s), { pickScope(state, s, importing) }, if (i == 0) wide.focusRequester(first) else wide)
        }
        PadButton(stringResource(R.string.saves_close), close, wide)
    }
}

/** Goes on with [scope]: to the kind of file to import, or to the export. */
internal fun pickScope(state: SavesState, scope: SaveScope, importing: Boolean) {
    if (importing) {
        state.dialog = SavesDialog.ImportKind(scope.scope)
    } else {
        state.dialog = null
        state.exportCurrent(scope.scope)
    }
}

/** A ZIP made by the vault, or a plain save file. */
@Composable
private fun ImportKindDialog(state: SavesState, ref: ScopeRef, pickers: Pickers) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val close = { state.dialog = null }
    PodDialog(state.find(ref)?.let { scopeName(it) }.orEmpty(), close) {
        val wide = Modifier.fillMaxWidth()
        PadButton(stringResource(R.string.saves_import_zip), { close(); pickers.zip(ref) }, wide.focusRequester(first))
        PadButton(stringResource(R.string.saves_import_file), { close(); pickers.file(ref) }, wide)
        PadButton(stringResource(R.string.saves_close), close, wide)
    }
}

/** The automatic snapshot, the import of a ZIP, the emulators with what each needs and the export of their whole shared folders. */
@Composable
private fun SettingsDialog(state: SavesState, pickers: Pickers) {
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val close = { state.dialog = null }
    PodDialog(stringResource(R.string.saves_settings), close, maxWidth = 520.dp) {
        val wide = Modifier.fillMaxWidth()
        PadButton(stringResource(if (state.auto) R.string.saves_auto_on else R.string.saves_auto_off), { state.toggleAuto() }, wide.focusRequester(first))
        PadButton(stringResource(R.string.saves_import_vault), { close(); pickers.zip(null) }, wide)
        state.library?.emulators.orEmpty().forEach { e ->
            val status = if (e.reach in UNREACHABLE_CODES) R.string.saves_unreachable_title else R.string.saves_reachable
            PadButton(e.name + " · " + stringResource(status), { state.dialog = SavesDialog.Unreachable(e) }, wide)
        }
        // The whole folders (Eden's saves of every Switch game): each game is versioned on its own, the folder only exported.
        state.library?.emulators.orEmpty().filter { it.reach !in UNREACHABLE_CODES }.forEach { e ->
            e.shared.forEach { f ->
                PadButton(stringResource(R.string.saves_export_folder, e.name, f.label), { state.exportFolder(e.id, f.id) }, wide)
            }
        }
        PadButton(stringResource(R.string.saves_close), close, wide)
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
        if (uri != null && input != null && ref != null) state.importFile(input, displayName(context, uri), ref)
    }
    return Pickers(
        folder = { emulator = it; tree.launch(null as Uri?) },
        zip = { target = it; zip.launch(arrayOf("application/zip", "application/octet-stream")) },
        file = { target = it; file.launch(arrayOf("*/*")) },
    )
}

/** The name the document provider gives [uri]: a restore writes the file under it. */
private fun displayName(context: Context, uri: Uri): String {
    val columns = arrayOf(OpenableColumns.DISPLAY_NAME)
    val name = context.contentResolver.query(uri, columns, null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
    return name ?: uri.lastPathSegment ?: "import"
}

/** A question with a confirm button; the confirm one takes the focus. */
@Composable
private fun ConfirmDialog(title: String, body: String, confirm: String, onConfirm: () -> Unit, onCancel: () -> Unit) {
    PodDialog(title, onCancel) {
        Text(body, color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
        DialogButtons(confirm, onConfirm, onCancel)
    }
}

/**
 * What can be done with one version. First it says whether it is the active save (what the emulator holds now) and,
 * when it is not and the emulator can be reached, offers to make it the active one; then pin, export and delete.
 */
@Composable
private fun VersionDialog(state: SavesState, d: SavesDialog.Version) {
    val scope = state.find(d.scope)
    val version = scope?.versions?.firstOrNull { it.id == d.id }
    val back = { state.dialog = null }
    if (version == null) {
        back()
        return
    }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val active = scope.active == d.id
    val canUse = !active && scope.unreachable == null
    PodDialog(formatMoment(version.createdAt) + " · " + stringResource(reasonRes(version.reason)), back, maxWidth = 480.dp) {
        val body = when {
            active -> stringResource(R.string.saves_is_active)
            canUse -> restoreBody(scope, R.string.saves_make_active_body)
            else -> null
        }
        body?.let { Text(it, color = LocalZTheme.current.textSecondary, fontSize = 14.sp) }
        val wide = Modifier.fillMaxWidth()
        if (canUse) PadButton(stringResource(R.string.saves_make_active), { state.restore(d.id); back() }, wide.focusRequester(first))
        val pinFocus = if (canUse) wide else wide.focusRequester(first)
        PadButton(stringResource(if (version.pinned) R.string.saves_unpin else R.string.saves_pin), { state.pin(d.id, !version.pinned) }, pinFocus)
        PadButton(stringResource(R.string.saves_export_zip), { state.exportVersion(d.id, zip = true) }, wide)
        PadButton(stringResource(R.string.saves_export_raw), { state.exportVersion(d.id, zip = false) }, wide)
        PadButton(stringResource(R.string.saves_delete), { state.dialog = SavesDialog.ConfirmDelete(d.scope, d.id) }, wide)
        PadButton(stringResource(R.string.saves_close), back, wide)
    }
}

/** Why an emulator's saves cannot be reached and the one thing to do about it, plus the folder choice. */
@Composable
private fun UnreachableDialog(state: SavesState, emulator: SaveEmulator, pickers: Pickers) {
    val context = LocalContext.current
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
                { state.requestShizuku(); close() },
                main,
            )
            "SHIZUKU_NOT_INSTALLED", "SHIZUKU_NOT_RUNNING" -> PadButton(
                stringResource(R.string.saves_open_shizuku),
                { openShizukuApp(context); close() },
                main,
            )
            else -> PadButton(stringResource(R.string.saves_choose_folder), { pickers.folder(emulator.id) }, main)
        }
        if (emulator.reach != "FOLDER_NOT_FOUND") PadButton(stringResource(R.string.saves_choose_folder), { pickers.folder(emulator.id) }, wide)
        if (emulator.userFolder) PadButton(stringResource(R.string.saves_clear_folder), { state.setFolder(emulator.id, null); close() }, wide)
        PadButton(stringResource(R.string.saves_close), close, wide)
    }
}
