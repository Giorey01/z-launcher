package dev.zlauncher.saves.shizuku

import dev.zlauncher.saves.DirectFiles
import dev.zlauncher.saves.FileFailure
import dev.zlauncher.saves.PlacementSession
import kotlin.system.exitProcess

/**
 * The file service Shizuku starts in its own process (with its rights): the operations of [DirectFiles], seen through
 * AIDL. It has a public no-argument constructor because the Shizuku server creates it by class name. A failure
 * crosses the process boundary as an `IllegalStateException` whose message is the code of the [FileFailure]. The `place*`
 * calls run one [PlacementSession] at a time (a game folder into `Android/data`, `docs/spec/pc-games.md` section 3.6).
 */
class FileService : IFileService.Stub() {
    /** The file operations. */
    private val files = DirectFiles()

    /** The placement in progress, bound to the two paths it was started with. */
    private val placement = PlacementSession()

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

    override fun placeBegin(source: String, target: String) = coded { placement.begin(source, target) }

    override fun placeRename(): Boolean = coded { placement.rename() }

    override fun placeCopy() = coded { placement.copy() }

    override fun placeDeleteSource() = coded { placement.deleteSource() }

    override fun placeDeleteTarget() = coded { placement.deleteTarget() }

    override fun placeEnd() = coded { placement.end() }

    /** Runs [block], turning a [FileFailure] into an exception Binder can carry. */
    @Suppress("SwallowedException")
    private inline fun <T> coded(block: () -> T): T = try {
        block()
    } catch (e: FileFailure) {
        throw IllegalStateException(e.code)
    }
}
