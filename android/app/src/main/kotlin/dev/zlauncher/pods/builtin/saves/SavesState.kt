package dev.zlauncher.pods.builtin.saves

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.GameSaves
import dev.zlauncher.core.nativecore.SaveEmulator
import dev.zlauncher.core.nativecore.SaveLibrary
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.core.nativecore.ScopeRef
import dev.zlauncher.pods.builtin.builtinServices
import java.io.File
import java.io.InputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The dialog open over the saves screens; at most one. */
sealed interface SavesDialog {
    /** What can be done with one version. */
    data class Version(
        /** The scope of the version. */
        val scope: ScopeRef,
        /** Id of the version. */
        val id: Long,
    ) : SavesDialog

    /** A save the emulator holds and the vault has no copy of: whether to copy it. */
    data class Current(
        /** Its place. */
        val scope: ScopeRef,
    ) : SavesDialog

    /** Asking whether to delete a version. */
    data class ConfirmDelete(
        /** The scope of the version. */
        val scope: ScopeRef,
        /** Id of the version. */
        val id: Long,
    ) : SavesDialog

    /** Why an emulator's saves cannot be reached, and what to do. */
    data class Unreachable(
        /** The emulator. */
        val emulator: SaveEmulator,
    ) : SavesDialog

    /** The settings of the vault and the state of the emulators. */
    data object Settings : SavesDialog

    /** Which of the places of the game to export or import into. */
    data class PickScope(
        /** `true` to import, `false` to export. */
        val importing: Boolean,
    ) : SavesDialog

    /** What kind of file to import into a scope. */
    data class ImportKind(
        /** The scope. */
        val scope: ScopeRef,
    ) : SavesDialog

    /** Asking whether to put an imported version into the emulator now. */
    data class Apply(
        /** The scope of the version. */
        val scope: ScopeRef,
        /** Id of the version. */
        val id: Long,
    ) : SavesDialog
}

/**
 * What the saves screens (the game tab and the vault) share: the data read from the core, the open dialog and the
 * actions. Every action calls the core on the IO dispatcher, then reads the data again and tells the user the result
 * with the launcher's notice ([notify]).
 */
class SavesState(
    context: Context,
    private val scope: CoroutineScope,
    /** The game whose sheet shows the saves; `null` for the Pod's own screen, which lists the games. */
    private val sheetGame: Long?,
    private val notify: (String) -> Unit,
) {
    /** The application context. */
    private val appContext = context.applicationContext

    /** The services of the launcher for built-in Pods. */
    private val services = appContext.builtinServices()

    /** The game whose saves are open, `null` while the grid is shown. */
    var selected by mutableStateOf(sheetGame)
        private set

    /** The entry of the game opened from the grid. */
    var shown by mutableStateOf<GameEntry?>(null)
        private set

    /** The saves of the open game; `null` until read. */
    var game by mutableStateOf<GameSaves?>(null)
        private set

    /** The games that have saves, for the grid; `null` until read. */
    var library by mutableStateOf<SaveLibrary?>(null)
        private set

    /** What the user searches in the grid. */
    var query by mutableStateOf("")

    /** Whether the on-screen keyboard is open. */
    var keyboard by mutableStateOf(false)

    /** Whether every version of the open game is listed, not only the latest ones. */
    var allVersions by mutableStateOf(false)

    /** The ids of the games the query matches, best first; `null` without a query. */
    var matches by mutableStateOf<List<Long>?>(null)
        private set

    /** Whether a snapshot is taken at the end of a game. */
    var auto by mutableStateOf(true)
        private set

    /** The dialog open, if any. */
    var dialog by mutableStateOf<SavesDialog?>(null)

    /** Whether an action is running. */
    var working by mutableStateOf(false)
        private set

    /** The installed packages the core looks the emulators up in. */
    private suspend fun packages(): List<String> = services.installedPackages()

    /** Reads the data again. */
    fun reload() {
        scope.launch { load() }
    }

    /** Reads the saves of the open game (or the grid, with none open) and the setting. */
    suspend fun load() {
        guarded {
            val packages = packages()
            auto = services.core.call { it.savesAutoSnapshot() }
            val id = selected
            if (id != null) game = services.core.call { it.gameSaves(id, packages) } else library = services.core.call { it.saveLibrary(packages) }
        }
    }

    /** Opens the saves of [entry]. */
    fun open(entry: GameEntry) {
        shown = entry
        game = null
        allVersions = false
        selected = entry.id
        reload()
    }

    /** Back: closes the dialog, then the keyboard, then the open game; `false` when there is nothing to close. */
    fun back(): Boolean = when {
        dialog != null -> true.also { dialog = null }
        keyboard -> true.also { keyboard = false }
        selected != null && sheetGame == null -> true.also { selected = null; reload() }
        else -> false
    }

    /** Searches the titles of the library for [query]. */
    suspend fun search() {
        val text = query.trim()
        matches = if (text.isEmpty()) null else services.core.call { it.searchGames(text, Int.MAX_VALUE.toUInt()) }.map { it.id }
    }

    /** The name of the emulator whose scope holds the version [id]. */
    private fun nameOfVersion(id: Long): String =
        game?.scopes.orEmpty().firstOrNull { s -> s.versions.any { it.id == id } }?.emulatorName.orEmpty()

    /** The scope named by [ref] in what was read. */
    fun find(ref: ScopeRef): SaveScope? = game?.scopes.orEmpty().firstOrNull { it.scope == ref }

    /** Takes a snapshot of every place of the game that can be read and holds files, or only of [only]. */
    fun saveNow(only: ScopeRef? = null) = act {
        val packages = packages()
        val readable = game?.scopes.orEmpty().filter { readable(it) && (only == null || it.scope == only) }
        val created = readable.count { s -> services.core.call { it.snapshotScope(s.scope, packages, null) }.status == "CREATED" }
        notify(
            when {
                readable.isEmpty() -> appContext.getString(R.string.saves_done_empty)
                created == 0 -> appContext.getString(R.string.saves_done_unchanged)
                else -> appContext.getString(R.string.saves_saved_now, created)
            },
        )
    }

    /** Exports what [ref] holds now as a ZIP; what cannot be read exports its latest version. */
    fun exportCurrent(ref: ScopeRef) = act(find(ref)?.emulatorName.orEmpty()) {
        val scope = find(ref) ?: return@act
        val taken = if (readable(scope)) packages().let { p -> services.core.call { it.snapshotScope(ref, p, null) }.snapshotId } else null
        val id = taken ?: scope.versions.firstOrNull()?.id
        if (id == null) {
            notify(appContext.getString(R.string.saves_nothing_export))
        } else {
            val path = services.core.call { it.exportSnapshotZip(id) }
            notify(appContext.getString(R.string.saves_done_exported, path))
        }
    }

    /** Exports what the shared folder [location] of [emulator] holds now as a ZIP; nothing goes into the vault. */
    fun exportFolder(emulator: String, location: String) = act {
        val path = packages().let { p -> services.core.call { it.exportSharedNow(emulator, location, p) } }
        notify(if (path == null) appContext.getString(R.string.saves_nothing_export) else appContext.getString(R.string.saves_done_exported, path))
    }

    /** Restores the version [id]. */
    fun restore(id: Long) = act(nameOfVersion(id)) {
        val packages = packages()
        val report = services.core.call { it.restoreSnapshot(id, packages) }
        notify(appContext.getString(if (report.safetySnapshot != null) R.string.saves_done_restored else R.string.saves_done_restored_plain))
    }

    /** Pins or unpins the version [id]. */
    fun pin(id: Long, pinned: Boolean) = act { services.core.call { it.pinSnapshot(id, pinned) } }

    /** Deletes the version [id]. */
    fun delete(id: Long) = act {
        services.core.call { it.deleteSnapshot(id) }
        notify(appContext.getString(R.string.saves_done_deleted))
    }

    /** Exports the version [id]: as a ZIP when [zip], else its files. */
    fun exportVersion(id: Long, zip: Boolean) = act {
        val path = services.core.call { if (zip) it.exportSnapshotZip(id) else it.exportSnapshotRaw(id) }
        notify(appContext.getString(R.string.saves_done_exported, path))
    }

    /** Imports a ZIP read from [input] as a version of [ref] (`null`: the scope the ZIP names). */
    fun importZip(input: InputStream, ref: ScopeRef?) = act {
        val file = copyToCache(input, "saves-import.zip")
        val id = try {
            services.core.call { it.importSavesZip(file.path, ref) }
        } finally {
            file.delete()
        }
        imported(ref, id)
    }

    /** Imports the file read from [input], named [name], as a version of [ref]. */
    fun importFile(input: InputStream, name: String, ref: ScopeRef) = act {
        val dir = File(appContext.cacheDir, "saves-import-raw").apply { deleteRecursively(); mkdirs() }
        val file = File(dir, name.substringAfterLast('/'))
        input.use { src -> file.outputStream().use { src.copyTo(it) } }
        // A copy of what is there first: it says under which name the imported file goes, and it is kept.
        find(ref)?.takeIf(::readable)?.let { packages().let { p -> services.core.call { it.snapshotScope(ref, p, null) } } }
        val id = try {
            services.core.call { it.importSavesRaw(file.path, ref) }
        } finally {
            dir.deleteRecursively()
        }
        imported(ref, id)
    }

    /** Tells the user of the new version [id] and, when [ref] can be written, asks whether to use it now. */
    private fun imported(ref: ScopeRef?, id: Long) {
        notify(appContext.getString(R.string.saves_done_imported))
        if (ref != null && find(ref)?.unreachable == null) dialog = SavesDialog.Apply(ref, id)
    }

    /** Sets (or with `null` removes) the folder chosen for [emulator]. */
    fun setFolder(emulator: String, path: String?) = act { services.core.call { it.setSaveFolder(emulator, path) } }

    /** Turns the snapshot at the end of a game on or off. */
    fun toggleAuto() = act { services.core.call { it.setSavesAutoSnapshot(!auto) } }

    /** Asks for the Shizuku permission and reads the data again when it is answered. */
    fun requestShizuku() = services.requestShizukuPermission { reload() }

    /** Copies [input] to a file of the cache. */
    private suspend fun copyToCache(input: InputStream, name: String): File = withContext(Dispatchers.IO) {
        File(appContext.cacheDir, name).also { f -> input.use { src -> f.outputStream().use { src.copyTo(it) } } }
    }

    /** Runs [block] as an action: shows that it works, reports a failure, reads the data again. */
    private fun act(who: String = "", block: suspend () -> Unit) {
        if (working) return
        scope.launch {
            working = true
            guarded(who, block)
            working = false
            load()
        }
    }

    /** Runs [block]; a failure of the core becomes a notice. */
    private suspend fun guarded(who: String = "", block: suspend () -> Unit) {
        try {
            block()
        } catch (e: CoreException.Saves) {
            notify(errorText(appContext, e.code, who))
        } catch (e: CoreException) {
            notify(appContext.getString(R.string.saves_err_generic, e.javaClass.simpleName))
        }
    }
}

/** The text of an error code of the vault about the emulator [who]. */
private fun errorText(context: Context, code: String, who: String): String {
    if (code in UNREACHABLE_CODES) return context.getString(reachRes(code), who)
    return errorRes(code)?.let(context::getString) ?: context.getString(R.string.saves_err_generic, code)
}
