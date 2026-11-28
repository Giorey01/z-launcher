package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.JingleTarget
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** Jingles and the music fade times (RF-52), through the real Rust library. */
class JingleCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A core over one GBA game, a picked audio file, and the game's id. */
    private fun fixture(): Triple<Core, File, Long> {
        val dir = Files.createTempDirectory("zl-jingle-test").toFile()
        File(dir, "Games/gba").apply { mkdirs() }.let { File(it, "Alpha.gba").writeText("x") }
        val core = Core(File(dir, "data").path)
        core.addRoot(File(dir, "Games").path, null)
        core.scan(Quiet)
        val audio = File(dir, "pick.ogg").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        return Triple(core, audio, core.games("gba").single().id)
    }

    /** A game has its own jingle first and its console's after; a file that is not audio is refused. */
    @Test
    fun gameJingleWinsAndTextFilesAreRefused() {
        val (core, audio, id) = fixture()
        assertNull(core.jingleForGame(id))
        core.setJingle(JingleTarget.Platform("gba"), audio.path)
        assertTrue(core.jingleForGame(id)!!.fromPlatform)
        core.setJingle(JingleTarget.Game(id), audio.path)
        assertFalse(core.jingleForGame(id)!!.fromPlatform)
        assertTrue(core.hasJingle(JingleTarget.Game(id)))
        core.clearJingle(JingleTarget.Game(id))
        assertTrue(core.jingleForGame(id)!!.fromPlatform)
        val text = File(audio.parentFile, "notes.txt").apply { writeText("no") }
        try {
            core.setJingle(JingleTarget.Game(id), text.path)
            fail("a text file is not a jingle")
        } catch (e: CoreException.InvalidInput) {
            assertNotNull(e)
        }
    }

    /** The music fades have the times of the settings: the fade back is the slower one. */
    @Test
    fun fadesComeFromTheCore() {
        val fades = fixture().first.musicFades()
        assertTrue(fades.outMs > 0u)
        assertTrue(fades.inMs > fades.outMs)
        assertEquals(600u, fades.outMs)
    }
}
