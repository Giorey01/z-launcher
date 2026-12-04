package dev.zlauncher.saves

import android.os.Build
import android.os.Environment
import dev.zlauncher.core.nativecore.SaveAccessState
import dev.zlauncher.core.nativecore.SaveEntry
import dev.zlauncher.core.nativecore.SaveFileException
import dev.zlauncher.core.nativecore.SaveFiles
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.saves.shizuku.IFileService

/** The pieces [AppSaveFiles] asks the system for, so a test can give its own. */
interface SaveEnvironment {
    /** Root of the shared storage. */
    fun storageRoot(): String

    /** Whether the user gave access to all files. */
    fun hasAllFiles(): Boolean

    /** Whether all-files access also opens `Android/data` (Android 10 and earlier). */
    fun androidDataDirect(): Boolean

    /** The state of Shizuku. */
    fun shizuku(): ShizukuState

    /** The Shizuku file service, `null` when it cannot be reached. */
    fun shizukuFiles(): IFileService?
}

/**
 * The emulators' files for the Rust core (RF-81): `java.io.File` for the shared storage, the Shizuku service for
 * `Android/data` when the app cannot open it itself, and [SaveFileException.Unreachable] when neither is available.
 */
class AppSaveFiles(private val env: SaveEnvironment, private val direct: DirectFiles = DirectFiles()) : SaveFiles {
    override fun state(): SaveAccessState {
        val all = env.hasAllFiles()
        return SaveAccessState(env.storageRoot(), all, all && env.androidDataDirect(), env.shizuku())
    }

    override fun list(dir: String): List<SaveEntry> = run(dir, { it.list(dir).map(::entry) }) { svc ->
        svc.list(dir).mapNotNull { FileInfo.parse(it) }.map(::entry)
    }

    override fun stat(path: String): SaveEntry? = run(path, { it.stat(path)?.let(::entry) }) { svc ->
        FileInfo.parse(svc.stat(path))?.let(::entry)
    }

    override fun read(path: String, offset: ULong, max: UInt): ByteArray =
        run(path, { it.read(path, offset.toLong(), max.toInt()) }) { it.read(path, offset.toLong(), max.toInt()) }

    override fun writeBegin(path: String) = run(path, { it.writeBegin(path) }) { it.writeBegin(path) }

    override fun writeChunk(path: String, bytes: ByteArray) = run(path, { it.writeChunk(path, bytes) }) { it.writeChunk(path, bytes) }

    override fun writeFinish(path: String, mtimeMs: Long) = run(path, { it.writeFinish(path, mtimeMs) }) { it.writeFinish(path, mtimeMs) }

    override fun writeAbort(path: String) {
        runCatching { run(path, { it.writeAbort(path) }) { it.writeAbort(path) } }
    }

    override fun remove(path: String) = run(path, { it.remove(path) }) { it.remove(path) }

    /** Runs [local] on the real files or [remote] on the Shizuku service, whichever the path needs, mapping failures. */
    @Suppress("SwallowedException")
    private fun <T> run(path: String, local: (DirectFiles) -> T, remote: (IFileService) -> T): T = try {
        // The state asks Shizuku over IPC: only a path in Android/data needs it, and the search reads hundreds of others.
        if (SavePaths.isRestricted(path) && SavePaths.needsShizuku(path, state())) {
            remote(env.shizukuFiles() ?: throw SaveFileException.Unreachable())
        } else {
            local(direct)
        }
    } catch (e: FileFailure) {
        throw errorOf(e.code)
    } catch (e: IllegalStateException) {
        throw errorOf(e.message.orEmpty())
    } catch (e: android.os.RemoteException) {
        throw SaveFileException.Io()
    }

    /** The entry of a [FileInfo]. */
    private fun entry(f: FileInfo) = SaveEntry(f.name, f.isDir, f.size.toULong(), f.mtimeMs)

    /** The error of a code. */
    private fun errorOf(code: String): SaveFileException = when (code) {
        "NOT_FOUND" -> SaveFileException.NotFound()
        "DENIED" -> SaveFileException.Denied()
        else -> SaveFileException.Io()
    }
}

/** The real system, for the app. */
class SystemSaveEnvironment(
    private val allFiles: () -> Boolean,
    private val shizuku: dev.zlauncher.saves.shizuku.ShizukuClient,
) : SaveEnvironment {
    override fun storageRoot(): String = Environment.getExternalStorageDirectory().path

    override fun hasAllFiles(): Boolean = allFiles()

    override fun androidDataDirect(): Boolean = Build.VERSION.SDK_INT < Build.VERSION_CODES.R

    override fun shizuku(): ShizukuState = shizuku.state()

    override fun shizukuFiles(): IFileService? = shizuku.files()
}
