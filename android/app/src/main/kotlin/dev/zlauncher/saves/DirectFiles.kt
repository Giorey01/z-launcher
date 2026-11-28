package dev.zlauncher.saves

import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.io.RandomAccessFile

/** Failure of a file operation; [code] is `NOT_FOUND`, `DENIED` or `IO`, the same spelling the Shizuku service uses. */
class FileFailure(val code: String) : Exception(code)

/** A file or folder as the core sees it. */
data class FileInfo(
    /** Name without the folder. */
    val name: String,
    /** Whether it is a folder. */
    val isDir: Boolean,
    /** Size in bytes (0 for a folder). */
    val size: Long,
    /** Modification time, Unix milliseconds. */
    val mtimeMs: Long,
) {
    /** The line the Shizuku service sends: name, `D` or `F`, size and time, separated by tabs. */
    fun toLine(): String = "$name\t${if (isDir) "D" else "F"}\t$size\t$mtimeMs"

    /** Reading of the lines [toLine] writes. */
    companion object {
        /** The entry of [line], or `null` for an empty or malformed one. */
        fun parse(line: String): FileInfo? {
            val parts = line.split('\t')
            if (parts.size != FIELDS) return null
            val (name, kind) = parts
            val (sizeText, timeText) = parts.drop(2)
            val size = sizeText.toLongOrNull()
            val time = timeText.toLongOrNull()
            return if (size == null || time == null || kind !in setOf("D", "F")) null else FileInfo(name, kind == "D", size, time)
        }

        /** Fields of a line. */
        private const val FIELDS = 4
    }
}

/**
 * File operations on the real file system, for shared storage (with All Files Access) and, run inside Shizuku's
 * process, for `Android/data`. A write goes to `<path>.zlpart` and is renamed into place when finished, so a file is
 * whole or what it was before (docs/spec/saves.md section 7).
 */
class DirectFiles {
    /** The direct children of [dir]. */
    fun list(dir: String): List<FileInfo> {
        val folder = File(dir)
        val children = guard(folder) { folder.listFiles() } ?: throw FileFailure(if (folder.isDirectory) "DENIED" else "NOT_FOUND")
        return children.map { info(it) }.sortedBy { it.name }
    }

    /** The entry at [path], `null` when there is none. */
    fun stat(path: String): FileInfo? {
        val file = File(path)
        return if (guard(file) { file.exists() }) info(file) else null
    }

    /** Up to [max] bytes of the file at [path] from [offset]; empty at the end. */
    fun read(path: String, offset: Long, max: Int): ByteArray {
        val file = File(path)
        return guard(file) {
            RandomAccessFile(file, "r").use { raf ->
                if (offset >= raf.length()) return@use ByteArray(0)
                raf.seek(offset)
                val buf = ByteArray(max)
                val n = raf.read(buf)
                if (n <= 0) ByteArray(0) else buf.copyOf(n)
            }
        }
    }

    /** Starts the temporary file of [path], creating the folders above it. */
    fun writeBegin(path: String) {
        val part = partOf(path)
        guard(part) {
            part.parentFile?.mkdirs()
            part.delete()
            if (!part.createNewFile()) throw IOException("cannot create")
        }
    }

    /** Appends [bytes] to the temporary file of [path]. */
    fun writeChunk(path: String, bytes: ByteArray) {
        val part = partOf(path)
        if (!part.exists()) throw FileFailure("IO")
        guard(part) { part.appendBytes(bytes) }
    }

    /** Puts the temporary file in place of [path] and sets its time when [mtimeMs] is positive. */
    fun writeFinish(path: String, mtimeMs: Long) {
        val part = partOf(path)
        guard(part) {
            if (mtimeMs > 0) part.setLastModified(mtimeMs)
            val target = File(path)
            if (target.exists() && !target.delete()) throw IOException("cannot replace")
            if (!part.renameTo(target)) throw IOException("cannot rename")
        }
    }

    /** Drops the temporary file of [path]. */
    fun writeAbort(path: String) {
        partOf(path).delete()
    }

    /** Removes the file at [path]; a missing one is not an error. */
    fun remove(path: String) {
        val file = File(path)
        guard(file) { if (file.exists() && !file.delete()) throw IOException("cannot delete") }
    }

    /** The temporary file of [path]. */
    private fun partOf(path: String) = File("$path.zlpart")

    /** The entry of [file]. */
    private fun info(file: File) = FileInfo(file.name, file.isDirectory, if (file.isDirectory) 0 else file.length(), file.lastModified())

    /** Runs [block], turning what the file system throws into a [FileFailure]. */
    @Suppress("SwallowedException")
    private inline fun <T> guard(file: File, block: () -> T): T = try {
        block()
    } catch (e: FileFailure) {
        throw e
    } catch (e: SecurityException) {
        throw FileFailure("DENIED")
    } catch (e: FileNotFoundException) {
        throw FileFailure(if (file.exists()) "DENIED" else "NOT_FOUND")
    } catch (e: IOException) {
        throw FileFailure("IO")
    }
}
