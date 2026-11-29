package dev.zlauncher

import dev.zlauncher.saves.FileFailure
import dev.zlauncher.saves.PlacementSession
import dev.zlauncher.saves.TreeFiles
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The file service's side of a placement (`docs/spec/pc-games.md` §3.6): the verified copy, and the guard that keeps the
 * service from touching any path but the two it was started with. Real files in a temporary folder.
 */
class PlacementSessionTest {
    /** A volume with a game folder in `Download` and a restricted folder that does not exist yet. */
    private class Volume {
        /** The root of everything. */
        val root: File = Files.createTempDirectory("zl-placement-test").toFile()

        /** The game folder: two files, one in a sub-folder and bigger than the copy block. */
        val source = File(root, "Download/Game").also {
            File(it, "bin").mkdirs()
            File(it, "Game.exe").writeBytes(byteArrayOf(1, 2, 3))
            File(it, "bin/data.bin").writeBytes(ByteArray((1 shl 20) + 17) { i -> (i % 251).toByte() })
        }

        /** The restricted place the game goes to (its parent does not exist). */
        val target = File(root, "Android/data/com.droiddeck.launcher/files/steam/Game")
    }

    /** The code of the failure [block] throws. */
    private fun codeOf(block: () -> Unit): String = assertThrows(FileFailure::class.java) { block() }.code

    /** A verified copy brings every file, byte for byte, creates the folders above the target, and leaves the source. */
    @Test
    fun copyBringsEverythingAndKeepsTheSource() {
        val v = Volume()
        val session = PlacementSession()
        session.begin(v.source.path, v.target.path)
        session.copy()
        assertArrayEquals(File(v.source, "bin/data.bin").readBytes(), File(v.target, "bin/data.bin").readBytes())
        assertArrayEquals(byteArrayOf(1, 2, 3), File(v.target, "Game.exe").readBytes())
        assertTrue(v.source.isDirectory)
    }

    /** The source goes only after a copy of this session, and then it is gone with everything in it. */
    @Test
    fun theSourceIsDeletedOnlyAfterTheCopy() {
        val v = Volume()
        val session = PlacementSession()
        session.begin(v.source.path, v.target.path)
        assertEquals("INVALID", codeOf { session.deleteSource() })
        assertTrue(v.source.isDirectory)
        session.copy()
        session.deleteSource()
        assertFalse(v.source.exists())
        assertTrue(File(v.target, "Game.exe").isFile)
    }

    /** The target is deleted only when this session started a copy that did not finish; never a finished or foreign one. */
    @Test
    fun theTargetIsDeletedOnlyAfterAFailedCopy() {
        val v = Volume()
        val session = PlacementSession()
        session.begin(v.source.path, v.target.path)
        assertEquals("INVALID", codeOf { session.deleteTarget() })
        session.copy()
        assertEquals("INVALID", codeOf { session.deleteTarget() })
        assertTrue("a finished copy stays", File(v.target, "Game.exe").isFile)
    }

    /** A source with a link in it fails the copy with `IO`, and the half copy can be removed. */
    @Test
    fun aLinkFailsTheCopyAndTheLeftoversGo() {
        val v = Volume()
        Files.createSymbolicLink(File(v.source, "link").toPath(), File(v.root, "elsewhere").toPath())
        val session = PlacementSession()
        session.begin(v.source.path, v.target.path)
        assertEquals("IO", codeOf { session.copy() })
        assertTrue(v.target.exists())
        session.deleteTarget()
        assertFalse(v.target.exists())
        assertTrue(File(v.source, "Game.exe").isFile)
    }

    /** The rename moves a folder within a volume and creates the folders above the target. */
    @Test
    fun renameMovesTheFolderOnTheSameVolume() {
        val v = Volume()
        val session = PlacementSession()
        session.begin(v.source.path, v.target.path)
        assertTrue(session.rename())
        assertFalse(v.source.exists())
        assertTrue(File(v.target, "bin/data.bin").isFile)
    }

    /** Paths the service refuses: relative, with `..` or `.`, trailing or doubled slash; a source in `Android/data`; a target outside it. */
    @Test
    fun theGuardRefusesPathsItShouldNotTouch() {
        val v = Volume()
        val good = v.target.path
        val bad = listOf(
            "Download/Game" to good,
            "${v.source.path}/../Game" to good,
            "${v.source.path}/" to good,
            v.source.path to "${v.root.path}/Android/data/x/./Game",
            v.source.path to "${v.root.path}//Android/data/x/Game",
            v.source.path to "${v.root.path}/Download/Other",
            "${v.root.path}/Android/data/x/Game" to good,
            v.source.path to v.source.path,
            v.source.path to "${v.source.path}/Android/data/inside",
            v.root.path to good,
            "/" to good,
        )
        for ((source, target) in bad) {
            assertEquals("$source -> $target", "INVALID", codeOf { PlacementSession().begin(source, target) })
        }
        assertTrue("nothing was touched", File(v.source, "Game.exe").isFile)
    }

    /** A folder that is not there is `NOT_FOUND`, a taken target is `IO`, and nothing runs before `begin` or after `end`. */
    @Test
    fun missingSourceTakenTargetAndUnboundCalls() {
        val v = Volume()
        assertEquals("NOT_FOUND", codeOf { PlacementSession().begin(File(v.root, "Download/Nope").path, v.target.path) })
        v.target.mkdirs()
        assertEquals("IO", codeOf { PlacementSession().begin(v.source.path, v.target.path) })
        val unbound = PlacementSession()
        assertEquals("INVALID", codeOf { unbound.copy() })
        assertEquals("INVALID", codeOf { unbound.rename() })
        v.target.deleteRecursively()
        unbound.begin(v.source.path, v.target.path)
        unbound.end()
        assertEquals("INVALID", codeOf { unbound.copy() })
        assertFalse(v.target.exists())
    }

    /** A delete never follows a link: the file the link points to survives. */
    @Test
    fun deleteTreeDoesNotFollowLinks() {
        val v = Volume()
        val outside = File(v.root, "outside").also { it.mkdirs() }
        File(outside, "keep.txt").writeText("keep")
        Files.createSymbolicLink(File(v.source, "link").toPath(), outside.toPath())
        TreeFiles().deleteTree(v.source)
        assertFalse(v.source.exists())
        assertTrue(File(outside, "keep.txt").isFile)
    }
}
