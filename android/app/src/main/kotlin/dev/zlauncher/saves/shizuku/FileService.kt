package dev.zlauncher.saves.shizuku

import dev.zlauncher.saves.DirectFiles
import dev.zlauncher.saves.FileFailure
import kotlin.system.exitProcess

/**
 * The file service Shizuku starts in its own process (with its rights): the operations of [DirectFiles], seen through
 * AIDL. It has a public no-argument constructor because the Shizuku server creates it by class name. A failure
 * crosses the process boundary as an `IllegalStateException` whose message is the code of the [FileFailure].
 */
class FileService : IFileService.Stub() {
    /** The file operations. */
    private val files = DirectFiles()

    override fun destroy() {
        exitProcess(0)
    }

    override fun list(dir: String): List<String> = coded { files.list(dir).map { it.toLine() } }

    override fun stat(path: String): String = coded { files.stat(path)?.toLine().orEmpty() }

    override fun read(path: String, offset: Long, max: Int): ByteArray = coded { files.read(path, offset, max) }

    override fun writeBegin(path: String) = coded { files.writeBegin(path) }

    override fun writeChunk(path: String, bytes: ByteArray) = coded { files.writeChunk(path, bytes) }

    override fun writeFinish(path: String, mtimeMs: Long) = coded { files.writeFinish(path, mtimeMs) }

    override fun writeAbort(path: String) = coded { files.writeAbort(path) }

    override fun remove(path: String) = coded { files.remove(path) }

    /** Runs [block], turning a [FileFailure] into an exception Binder can carry. */
    @Suppress("SwallowedException")
    private inline fun <T> coded(block: () -> T): T = try {
        block()
    } catch (e: FileFailure) {
        throw IllegalStateException(e.code)
    }
}
