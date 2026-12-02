package dev.zlauncher.saves

import java.io.File
import java.io.IOException
import java.nio.file.AccessDeniedException
import java.nio.file.Files
import java.nio.file.LinkOption
import java.util.Arrays

/** Size of the blocks a file is copied and compared in. */
private const val COPY_BLOCK = 1 shl 20

/**
 * Whole folders: a verified copy and a delete that never follows a link. The Shizuku file service runs these on game
 * folders (`docs/spec/pc-games.md` section 3.6); they are plain `java.io`, so tests run them on a temporary folder.
 */
class TreeFiles {
    /**
     * Copies the folder [from] to [to] (which must not exist; the folders above it are created), file by file, and
     * compares every file with its copy. A link or anything that is not a file or a folder fails the copy (`IO`): what
     * was copied is left for the caller to remove.
     */
    fun copyVerified(from: File, to: File) {
        try {
            to.parentFile?.mkdirs()
            copyDir(from, to)
        } catch (e: AccessDeniedException) {
            fail("DENIED", e)
        } catch (e: IOException) {
            fail("IO", e)
        } catch (e: SecurityException) {
            fail("DENIED", e)
        }
    }

    /** Throws the [FileFailure] with [code], caused by [cause]. */
    private fun fail(code: String, cause: Exception): Nothing {
        throw FileFailure(code).also { it.initCause(cause) }
    }

    /** Deletes [root] and everything under it; a link is removed itself, never entered. A missing [root] is not an error. */
    fun deleteTree(root: File) {
        try {
            val path = root.toPath()
            if (!Files.exists(path, LinkOption.NOFOLLOW_LINKS)) return
            if (Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS)) root.listFiles()?.forEach { deleteTree(it) }
            if (!root.delete()) throw FileFailure("IO")
        } catch (e: SecurityException) {
            throw FileFailure("DENIED").also { it.initCause(e) }
        }
    }

    /** Copies the folder [from] to [to]. */
    private fun copyDir(from: File, to: File) {
        need(to.mkdir(), "cannot create $to")
        val children = from.listFiles()
        need(children != null, "cannot list $from")
        for (child in children.orEmpty().sortedBy { it.name }) {
            val target = File(to, child.name)
            need(!Files.isSymbolicLink(child.toPath()), "link")
            when {
                child.isDirectory -> copyDir(child, target)
                else -> copyFile(child, target)
            }
        }
        need(to.list()?.size == children?.size, "entries differ")
    }

    /** Fails the copy with an [IOException] unless [ok]. */
    private fun need(ok: Boolean, what: String) {
        if (!ok) throw IOException(what)
    }

    /** Copies one file and reads both back to compare them. */
    private fun copyFile(from: File, to: File) {
        need(from.isFile, "not a regular file")
        from.inputStream().use { input -> to.outputStream().use { input.copyTo(it, COPY_BLOCK) } }
        if (!sameContent(from, to)) throw IOException("copy differs from the original")
    }

    /** Whether both files hold the same bytes. */
    private fun sameContent(a: File, b: File): Boolean {
        if (a.length() != b.length()) return false
        a.inputStream().buffered(COPY_BLOCK).use { x ->
            b.inputStream().buffered(COPY_BLOCK).use { y -> return sameStreams(x, y) }
        }
    }

    /** Whether [x] and [y] give the same bytes up to the end of both. */
    private fun sameStreams(x: java.io.InputStream, y: java.io.InputStream): Boolean {
        val bx = ByteArray(COPY_BLOCK)
        val by = ByteArray(COPY_BLOCK)
        while (true) {
            val n = x.read(bx)
            if (n < 0) return y.read(by) < 0
            if (!fill(y, by, n) || !Arrays.equals(bx, 0, n, by, 0, n)) return false
        }
    }

    /** Reads exactly [n] bytes of [y] into [buf]; `false` when it ends before. */
    private fun fill(y: java.io.InputStream, buf: ByteArray, n: Int): Boolean {
        var got = 0
        while (got < n) {
            val m = y.read(buf, got, n - got)
            if (m < 0) return false
            got += m
        }
        return true
    }
}
