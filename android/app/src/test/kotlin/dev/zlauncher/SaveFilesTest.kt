package dev.zlauncher

import dev.zlauncher.core.nativecore.SaveAccessState
import dev.zlauncher.core.nativecore.SaveFileException
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.saves.AppSaveFiles
import dev.zlauncher.saves.DirectFiles
import dev.zlauncher.saves.FileFailure
import dev.zlauncher.saves.FileInfo
import dev.zlauncher.saves.SaveEnvironment
import dev.zlauncher.saves.SavePaths
import dev.zlauncher.saves.shizuku.IFileService
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** The Android side of the file access of the saves vault: the paths, Shizuku's state, direct files and routing. */
class SaveFilesTest {
    /** A state with the given gifts. */
    private fun state(all: Boolean, direct: Boolean) = SaveAccessState("/s", all, direct, ShizukuState.NOT_INSTALLED)

    /** Android/data and Android/obb are restricted, whatever the case and the volume; lookalikes are not. */
    @Test
    fun restrictedPathsAreAndroidDataAndObb() {
        assertTrue(SavePaths.isRestricted("/storage/emulated/0/Android/data/x/files"))
        assertTrue(SavePaths.isRestricted("/storage/1234-ABCD/android/OBB/x"))
        assertFalse(SavePaths.isRestricted("/storage/emulated/0/RetroArch"))
        assertFalse(SavePaths.isRestricted("/storage/emulated/0/Games/Android/dataset"))
        assertFalse(SavePaths.isRestricted("/storage/emulated/0/Android"))
    }

    /** A restricted path needs Shizuku unless the system itself opens it (Android 10 and earlier with all files). */
    @Test
    fun shizukuIsNeededOnlyWhereTheAppCannotOpenThePath() {
        val data = "/storage/emulated/0/Android/data/x"
        assertTrue(SavePaths.needsShizuku(data, state(all = true, direct = false)))
        assertFalse(SavePaths.needsShizuku(data, state(all = true, direct = true)))
        assertTrue(SavePaths.needsShizuku(data, state(all = false, direct = true)))
        assertFalse(SavePaths.needsShizuku("/storage/emulated/0/RetroArch", state(all = true, direct = false)))
    }

    /** The three facts the system gives make the four states. */
    @Test
    fun shizukuStateFollowsTheFacts() {
        assertEquals(ShizukuState.NOT_INSTALLED, SavePaths.shizukuState(installed = false, running = false, granted = false))
        assertEquals(ShizukuState.NOT_RUNNING, SavePaths.shizukuState(installed = true, running = false, granted = false))
        assertEquals(ShizukuState.NO_PERMISSION, SavePaths.shizukuState(installed = true, running = true, granted = false))
        assertEquals(ShizukuState.READY, SavePaths.shizukuState(installed = true, running = true, granted = true))
    }

    /** The lines the Shizuku service sends read back, and a bad line is refused. */
    @Test
    fun entryLinesRoundTrip() {
        val info = FileInfo("card.ps2", false, 8_388_608, 1_700_000_000_000)
        assertEquals(info, FileInfo.parse(info.toLine()))
        val folder = FileInfo("GC", true, 0, 5)
        assertEquals(folder, FileInfo.parse(folder.toLine()))
        assertNull(FileInfo.parse(""))
        assertNull(FileInfo.parse("a\tX\t1\t2"))
        assertNull(FileInfo.parse("a\tF\tbig\t2"))
    }

    /** A write is whole or absent, a read comes in blocks, and a missing file says so. */
    @Test
    fun directFilesWriteAtomicallyAndReadInBlocks() {
        val dir = Files.createTempDirectory("zl-direct-test").toFile()
        val files = DirectFiles()
        val path = File(dir, "a/b/card.bin").path
        files.writeBegin(path)
        files.writeChunk(path, byteArrayOf(1, 2, 3))
        assertNull("nothing in place before the end", files.stat(path))
        files.writeChunk(path, byteArrayOf(4, 5))
        files.writeFinish(path, 1_700_000_000_000)
        val entry = files.stat(path)!!
        assertEquals(5L, entry.size)
        assertEquals(1_700_000_000_000, entry.mtimeMs)
        assertArrayEquals(byteArrayOf(2, 3, 4), files.read(path, 1, 3))
        assertArrayEquals(byteArrayOf(5), files.read(path, 4, 10))
        assertEquals(0, files.read(path, 5, 10).size)
        assertEquals(listOf("card.bin"), files.list(File(dir, "a/b").path).map { it.name })
        files.writeBegin(path)
        files.writeChunk(path, byteArrayOf(9))
        files.writeAbort(path)
        assertEquals(5L, files.stat(path)!!.size)
        files.remove(path)
        files.remove(path)
        assertNull(files.stat(path))
        assertEquals("NOT_FOUND", assertThrows(FileFailure::class.java) { files.list(File(dir, "none").path) }.code)
        assertEquals("NOT_FOUND", assertThrows(FileFailure::class.java) { files.read(File(dir, "none").path, 0, 1) }.code)
    }

    /** A device for the routing tests. */
    private class Env(val root: String, val all: Boolean, val data: Boolean) : SaveEnvironment {
        override fun storageRoot() = root
        override fun hasAllFiles() = all
        override fun androidDataDirect() = data
        override fun shizuku() = ShizukuState.NOT_RUNNING
        override fun shizukuFiles(): IFileService? = null
    }

    /** Plain storage is served from the files; Android/data without a service is "unreachable", never a silent empty list. */
    @Test
    fun routingSendsRestrictedPathsToShizukuOrFails() {
        val dir = Files.createTempDirectory("zl-route-test").toFile()
        File(dir, "RetroArch").mkdirs()
        File(dir, "Android/data/p/files").mkdirs()
        val files = AppSaveFiles(Env(dir.path, all = true, data = false))
        assertEquals(listOf("RetroArch"), files.list(dir.path).map { it.name }.filter { it == "RetroArch" })
        assertThrows(SaveFileException.Unreachable::class.java) { files.list(File(dir, "Android/data/p/files").path) }
        assertThrows(SaveFileException.NotFound::class.java) { files.list(File(dir, "nothing").path) }
        val old = AppSaveFiles(Env(dir.path, all = true, data = true))
        assertEquals(emptyList<String>(), old.list(File(dir, "Android/data/p/files").path).map { it.name })
        assertEquals(false, files.state().androidDataDirect)
        assertEquals(true, old.state().androidDataDirect)
    }
}
