package dev.zlauncher

import dev.zlauncher.pcgames.PcBrowseMode
import dev.zlauncher.pcgames.browserEntries
import dev.zlauncher.pcgames.isExeName
import dev.zlauncher.pcgames.parentFolder
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the in-app file browser lists and where B goes up to (RF-94): plain folders and files, no Android needed. */
class PcBrowserTest {
    /** A folder with two subfolders, a hidden one, three exes (one in capitals) and other files. */
    private fun sample(): File {
        val dir = Files.createTempDirectory("zl-pc-browser").toFile()
        listOf("beta", "Alpha", ".hidden").forEach { File(dir, it).mkdir() }
        listOf("Zed.exe", "game.EXE", "setup.exe", "readme.txt", "game.exe.bak", ".secret.exe").forEach { File(dir, it).writeText("x") }
        File(dir, "folder.exe").mkdir()
        return dir
    }

    /** In exe mode the folders come first, then the exes, each by name without regard to case; hidden names are left out. */
    @Test
    fun exeModeListsFoldersThenExes() {
        val names = browserEntries(sample(), PcBrowseMode.EXE)!!.map { it.name }
        assertEquals(listOf("Alpha", "beta", "folder.exe", "game.EXE", "setup.exe", "Zed.exe"), names)
    }

    /** A folder named like an exe is a folder, and files are marked as such. */
    @Test
    fun foldersAreMarkedAsFolders() {
        val entries = browserEntries(sample(), PcBrowseMode.EXE)!!.associateBy { it.name }
        assertTrue(entries.getValue("folder.exe").isDirectory)
        assertFalse(entries.getValue("Zed.exe").isDirectory)
        assertTrue(entries.getValue("Zed.exe").path.endsWith("Zed.exe"))
    }

    /** In folder mode only folders are listed. */
    @Test
    fun folderModeListsOnlyFolders() {
        val names = browserEntries(sample(), PcBrowseMode.FOLDER)!!.map { it.name }
        assertEquals(listOf("Alpha", "beta", "folder.exe"), names)
    }

    /** A folder that is not there cannot be read: the browser says so instead of showing it empty. */
    @Test
    fun anUnreadableFolderIsNull() {
        assertNull(browserEntries(File(sample(), "missing"), PcBrowseMode.EXE))
    }

    /** The exe test looks at the end of the name only, in any case. */
    @Test
    fun exeNamesAreMatchedByTheirEnd() {
        assertTrue(isExeName("A.exe"))
        assertTrue(isExeName("a.ExE"))
        assertFalse(isExeName("a.exe.bak"))
        assertFalse(isExeName("exe"))
    }

    /** B goes to the parent inside a volume and to the list of volumes from the root of one. */
    @Test
    fun upStopsAtTheVolumes() {
        val roots = listOf(File("/storage/emulated/0"), File("/storage/ABCD-1234"))
        assertEquals(File("/storage/emulated/0/Games"), parentFolder(File("/storage/emulated/0/Games/Hades"), roots))
        assertNull(parentFolder(File("/storage/emulated/0"), roots))
        assertNull(parentFolder(File("/storage/ABCD-1234"), roots))
    }
}
