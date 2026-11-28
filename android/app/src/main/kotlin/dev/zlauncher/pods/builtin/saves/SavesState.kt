package dev.zlauncher.pods.builtin.saves

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameSaves
import dev.zlauncher.core.nativecore.SaveEmulator
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.core.nativecore.ScopeRef
import dev.zlauncher.core.nativecore.Vault
import dev.zlauncher.pods.builtin.builtinServices
import java.io.File
import java.io.InputStream
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The dialog open over the saves screens; at most one. */
sealed interface SavesDialog {
    /** The versions of a scope. */
    data class Versions(
        /** The scope. */
        val scope: ScopeRef,
    ) : SavesDialog

    /** What can be done with one version. */
    data class Version(
        /** The scope of the version. */
        val scope: ScopeRef,
        /** Id of the version. */
        val id: Long,
    ) : SavesDialog

    /** Asking whether to restore a version. */
    data class ConfirmRestore(
        /** The scope of the version. */
        val scope: ScopeRef,
        /** Id of the version. */
        val id: Long,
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
}

/**
 * What the saves screens (the game tab and the vault) share: the data read from the core, the open dialog and the
 * actions. Every action calls the core on the IO dispatcher, then reads the data again and tells the user the result
 * with the launcher's notice ([notify]).
 */
class SavesState(
    context: Context,
    private val scope: CoroutineScope,
    private val gameId: Long?,
    private val notify: (String) -> Unit,
) {
    /** The application context. */
    private val appContext = context.applicationContext

    /** The services of the launcher for built-in Pods. */
    private val services = appContext.builtinServices()

    /** The saves of the game, for the tab; `null` until read. */
    var game by mutableStateOf<GameSaves?>(null)
        private set

    /** The vault, for the Vault screen; `null` until read. */
    var vault by mutableStateOf<Vault?>(null)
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

    /** Reads the saves of the game (or the vault, with no game) and the setting. */
    suspend fun load() {
        guarded {
            val packages = packages()
            auto = services.core.call { it.savesAutoSnapshot() }
            if (gameId != null) game = services.core.call { it.gameSaves(gameId, packages) } else vault = services.core.call { it.savesVault(packages) }
        }
    }

    /** The name of the emulator whose scope holds the version [id]. */
    private fun nameOfVersion(id: Long): String {
        val all = game?.scopes.orEmpty() + vault?.consoles.orEmpty().flatMap { it.scopes }
        return all.firstOrNull { s -> s.versions.any { it.id == id } }?.emulatorName.orEmpty()
    }

    /** The scope named by [ref] in what was read. */
    fun find(ref: ScopeRef): SaveScope? {
        val all = game?.scopes.orEmpty() + vault?.consoles.orEmpty().flatMap { it.scopes }
        return all.firstOrNull { it.scope == ref }
    }

    /** Takes a snapshot of [ref]. */
    fun snapshot(ref: ScopeRef) = act(find(ref)?.emulatorName.orEmpty()) {
        val packages = packages()
        val out = services.core.call { it.snapshotScope(ref, packages, null) }
        notify(
            appContext.getString(
                when (out.status) {
                    "CREATED" -> R.string.saves_done_created
                    "EMPTY" -> R.string.saves_done_empty
                    "TOO_LARGE" -> R.string.saves_done_toolarge
                    else -> R.string.saves_done_unchanged
                },
            ),
        )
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

    /** Exports the version [id] as a ZIP. */
    fun exportZip(id: Long) = act {
        val path = services.core.call { it.exportSnapshotZip(id) }
        notify(appContext.getString(R.string.saves_done_exported, path))
    }

    /** Exports the files of the version [id]. */
    fun exportRaw(id: Long) = act {
        val path = services.core.call { it.exportSnapshotRaw(id) }
        notify(appContext.getString(R.string.saves_done_exported, path))
    }

    /** Imports a ZIP read from [input] as a version of [ref] (`null`: the scope the ZIP names). */
    fun importZip(input: InputStream, ref: ScopeRef?) = act {
        val file = copyToCache(input, "saves-import.zip")
        try {
            services.core.call { it.importSavesZip(file.path, ref) }
        } finally {
            file.delete()
        }
        notify(appContext.getString(R.string.saves_done_imported))
    }

    /** Imports the file read from [input], named [name], as a version of [ref]. */
    fun importFile(input: InputStream, name: String, ref: ScopeRef) = act {
        val dir = File(appContext.cacheDir, "saves-import-raw").apply { deleteRecursively(); mkdirs() }
        val file = File(dir, name.substringAfterLast('/'))
        input.use { src -> file.outputStream().use { src.copyTo(it) } }
        try {
            services.core.call { it.importSavesRaw(file.path, ref) }
        } finally {
            dir.deleteRecursively()
        }
        notify(appContext.getString(R.string.saves_done_imported))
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
            notify(errorText(e.code, who))
        } catch (e: CoreException) {
            notify(appContext.getString(R.string.saves_err_generic, e.javaClass.simpleName))
        }
    }

    /** The text of an error code of the vault. */
    private fun errorText(code: String, who: String): String {
        if (code in UNREACHABLE_CODES) return appContext.getString(reachRes(code), who)
        return errorRes(code)?.let(appContext::getString) ?: appContext.getString(R.string.saves_err_generic, code)
    }
}
