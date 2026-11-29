package dev.zlauncher.ui.pcgames

import android.content.Intent
import android.os.Environment
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.SdCard
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.pathOfSafTree
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.pcgames.BrowserEntry
import dev.zlauncher.pcgames.PcBrowseMode
import dev.zlauncher.pcgames.PcPurpose
import dev.zlauncher.pcgames.PcStep
import dev.zlauncher.pcgames.browserEntries
import dev.zlauncher.storage.Storage
import dev.zlauncher.ui.common.BackPill
import dev.zlauncher.ui.common.HeaderTitle
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.FocusRestorer
import dev.zlauncher.ui.theme.LocalZTheme
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** What a folder holds as the browser shows it; [entries] is `null` when the folder cannot be read. */
private class Listing(val entries: List<BrowserEntry>?)

/** Focus key of the "use this folder" row. */
private const val KEY_USE_HERE = "use-here"

/** Focus key of a volume or an entry: its path. */
private fun key(path: String) = "p:$path"

/**
 * The screen that picks something with the gamepad: an exe of a Windows game to add (RF-94) or the games folder of a
 * PC client (Settings). Without the all-files access it offers the system picker instead. Once something is picked
 * the screen shows the next steps of [dev.zlauncher.pcgames.PcAddFlow] (choice of the exe, confirmation, progress).
 */
@Composable
fun PcBrowseScreen(app: AppViewModel, screen: Screen.PcBrowse) {
    val flow = app.pcAdd
    val context = LocalContext.current
    val roots = remember { Storage.candidateFolders(context, Environment.getExternalStorageDirectory().path).map(::File) }
    SideEffect { flow.roots = roots }
    val step = flow.step
    Column(
        Modifier.fillMaxSize().background(LocalZTheme.current.backgroundBrush()).padding(horizontal = 24.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
            BackPill(onClick = { app.back() })
            HeaderTitle(browseTitle(screen.purpose), Modifier.padding(start = 12.dp))
        }
        when (step) {
            null -> BrowserBody(app, screen.purpose, roots)
            is PcStep.Choose -> ChooseExe(app, step)
            is PcStep.Confirm -> ConfirmGame(app, step)
            is PcStep.NeedsId -> NeedsClientId(app, step)
            is PcStep.Working -> Working(step)
            is PcStep.Refused -> {
                step.form?.let { ConfirmGame(app, it) }
                RefusedDialog(app, step)
            }
        }
    }
}

/** The title of the screen for what it picks. */
@Composable
private fun browseTitle(purpose: PcPurpose): String = when (purpose) {
    PcPurpose.AddGame -> stringResource(R.string.pc_browse_title)
    is PcPurpose.Storage -> stringResource(R.string.pc_browse_storage_title, purpose.clientName)
}

/** The picking part: the browser with the all-files access, the system picker without it. */
@Composable
private fun BrowserBody(app: AppViewModel, purpose: PcPurpose, roots: List<File>) {
    val allFiles = remember(app.resumeTick) { Storage.hasAllFilesAccess() }
    if (allFiles) Browser(app, purpose, roots) else NoAccess(app, purpose)
}

/** What the browser shows for the folder: its rows, whether it could not be read, and whether the list is there yet. */
private class BrowserView(val entries: List<BrowserEntry>, val unreadable: Boolean, val loaded: Boolean)

/** The folder of the browser as a list the pad walks: A enters a folder or picks the file, B goes up. */
@Composable
private fun Browser(app: AppViewModel, purpose: PcPurpose, roots: List<File>) {
    val dir = app.pcAdd.browseDir
    val mode = if (purpose == PcPurpose.AddGame) PcBrowseMode.EXE else PcBrowseMode.FOLDER
    val view = rememberView(dir, mode, roots)
    val memory = app.memory("pcbrowse:${dir?.path}")
    val theme = LocalZTheme.current
    Text(dir?.path ?: stringResource(R.string.pc_browse_volumes), color = theme.textSecondary, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    val useHere = dir != null && mode == PcBrowseMode.FOLDER
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (dir != null && useHere) item(KEY_USE_HERE) { UseFolderRow(app, purpose, dir, memory) }
        items(view.entries, key = { key(it.path) }) { entry ->
            BrowserRow(entryIcon(entry, dir), entry.name, null, memory.track(key(entry.path))) { activate(app, entry) }
        }
        noteOf(view)?.let { note -> item("note") { Text(stringResource(note), color = theme.textSecondary) } }
    }
    FocusRestorer(memory, app.resumeTick, view.loaded, if (useHere) KEY_USE_HERE else view.entries.firstOrNull()?.path?.let(::key))
}

/** The text under the rows when there is nothing to pick: the folder cannot be read, or holds nothing of the kind. */
private fun noteOf(view: BrowserView): Int? = when {
    view.unreadable -> R.string.pc_browse_unreadable
    view.loaded && view.entries.isEmpty() -> R.string.pc_browse_empty
    else -> null
}

/** The row that picks the folder being shown. */
@Composable
private fun UseFolderRow(app: AppViewModel, purpose: PcPurpose, dir: File, memory: FocusMemory) {
    BrowserRow(Icons.Rounded.CheckCircle, stringResource(R.string.pc_use_this_folder), dir.path, memory.track(KEY_USE_HERE)) {
        pickFolder(app, purpose, dir)
    }
}

/** What [dir] holds, read off the main thread; the list of [roots] when [dir] is `null`. */
@Composable
private fun rememberView(dir: File?, mode: PcBrowseMode, roots: List<File>): BrowserView {
    val listing by produceState<Listing?>(null, dir, mode) {
        value = null
        value = Listing(dir?.let { withContext(Dispatchers.IO) { browserEntries(it, mode) } })
    }
    if (dir == null) return BrowserView(roots.map { BrowserEntry(volumeName(it), it.path, true) }, unreadable = false, loaded = true)
    val read = listing
    return BrowserView(read?.entries.orEmpty(), unreadable = read != null && read.entries == null, loaded = read != null)
}

/** The icon of a row: a volume, a folder or an exe. */
private fun entryIcon(entry: BrowserEntry, dir: File?) = when {
    dir == null -> Icons.Rounded.SdCard
    entry.isDirectory -> Icons.Rounded.Folder
    else -> Icons.Rounded.Description
}

/** The name of a volume in the list of volumes: the internal storage or the name of the mount point. */
@Composable
private fun volumeName(root: File): String =
    if (root.path == Environment.getExternalStorageDirectory().path) stringResource(R.string.pc_volume_internal) else root.name

/** A on a row: enter the folder, or pick the exe. */
private fun activate(app: AppViewModel, entry: BrowserEntry) {
    if (entry.isDirectory) app.pcAdd.enter(File(entry.path)) else app.pcAdd.pickedExe(File(entry.path))
}

/** The folder [dir] was picked: the game folder to add, or a client's games folder. */
private fun pickFolder(app: AppViewModel, purpose: PcPurpose, dir: File) {
    when (purpose) {
        PcPurpose.AddGame -> app.pcAdd.pickedFolder(dir)
        is PcPurpose.Storage -> app.pcAdd.pickedStorage(purpose.clientId, dir)
    }
}

/** Without the all-files access: ask for it, or pick a folder with the system picker (a granted folder gives a path too). */
@Composable
private fun NoAccess(app: AppViewModel, purpose: PcPurpose) {
    val context = LocalContext.current
    val unknown = stringResource(R.string.msg_pc_tree_unknown)
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            context.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            val path = pathOfSafTree(uri.toString())
            if (path == null) app.message = UiMessage.literal(unknown) else pickFolder(app, purpose, File(path))
        }
    }
    val memory = app.memory("pcbrowse:noaccess")
    Text(stringResource(R.string.pc_no_access), color = LocalZTheme.current.textPrimary, fontSize = 16.sp)
    BrowserRow(Icons.Rounded.Lock, stringResource(R.string.pc_grant_access), null, memory.track("grant")) {
        runCatching { context.startActivity(Storage.allFilesSettingsIntent(context)) }
    }
    BrowserRow(Icons.Rounded.Folder, stringResource(R.string.pc_system_picker), stringResource(R.string.pc_system_picker_sub), memory.track("picker")) {
        picker.launch(null)
    }
    FocusRestorer(memory, app.resumeTick, true, "grant")
}

/** The exe choice: the folder holds several executables. */
@Composable
private fun ChooseExe(app: AppViewModel, step: PcStep.Choose) {
    val memory = app.memory("pcchoose:${step.folder}")
    Text(stringResource(R.string.pc_choose_exe, step.title), color = LocalZTheme.current.textPrimary, fontSize = 16.sp)
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(step.candidates, key = { key(it.path) }) { exe ->
            val info = stringResource(R.string.pc_exe_info, exe.bits.toInt(), exe.machine)
            BrowserRow(Icons.Rounded.Description, exe.relative, info, memory.track(key(exe.path))) { app.pcAdd.chose(exe) }
        }
    }
    FocusRestorer(memory, app.resumeTick, true, step.candidates.firstOrNull()?.path?.let(::key))
}

