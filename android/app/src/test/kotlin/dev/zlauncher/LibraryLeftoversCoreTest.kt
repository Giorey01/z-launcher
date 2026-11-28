package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.HashRun
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.ui.info.digestLines
import dev.zlauncher.ui.info.hashName
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The missing games list (RF-03) and the checksums of the game sheet (RF-05), through the real Rust library. */
class LibraryLeftoversCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A core over two GBA games whose files hold "x"; the core and the folder of the games. */
    private fun coreWithGames(): Pair<Core, File> {
        val dir = Files.createTempDirectory("zl-leftovers-test").toFile()
        val roms = File(dir, "Games/gba").apply { mkdirs() }
        File(roms, "Alpha.gba").writeText("x")
        File(roms, "Beta.gba").writeText("x")
        val core = Core(File(dir, "data").path)
        core.addRoot(File(dir, "Games").path, null)
        core.scan(Quiet)
        return core to roms
    }

    /** A file that vanished is listed, removing it leaves the other game, and a live game cannot be removed. */
    @Test
    fun missingGamesAreListedAndRemoved() {
        val (core, roms) = coreWithGames()
        assertTrue(core.missingGames().isEmpty())
        File(roms, "Beta.gba").delete()
        core.scan(Quiet)
        val missing = core.missingGames().single()
        assertEquals("Beta", missing.displayTitle)
        val alpha = core.games("gba").single()
        assertEquals(0u, core.removeMissingGames(listOf(alpha.id)))
        assertEquals(1u, core.removeMissingGames(listOf(missing.id)))
        assertTrue(core.missingGames().isEmpty())
        assertEquals(listOf("Alpha"), core.games("gba").map { it.displayTitle })
    }

    /** The sheet gets the three digests of a file, in the order it shows them. */
    @Test
    fun hashesReachTheSheetInOrder() {
        val (core, _) = coreWithGames()
        core.startHashing(null)
        val deadline = System.currentTimeMillis() + HASH_WAIT_MS
        while (core.hashStatus().run != HashRun.IDLE && System.currentTimeMillis() < deadline) Thread.sleep(POLL_MS)
        val hash = core.gameHashes(core.games("gba").first().id).single()
        assertEquals(listOf("CRC32", "MD5", "SHA1"), digestLines(hash).map { it.first })
        assertEquals("8cdc1683", digestLines(hash)[0].second.lowercase())
        assertEquals("9dd4e461268c8034f5c8564e155c67a6", digestLines(hash)[1].second.lowercase())
        assertTrue(hashName(hash).endsWith(".gba"))
    }

    /** Waiting limits of the hashing test. */
    private companion object {
        /** Longest wait for the hashing to end. */
        const val HASH_WAIT_MS = 15_000L

        /** Pause between two looks at the hashing state. */
        const val POLL_MS = 50L
    }
}
