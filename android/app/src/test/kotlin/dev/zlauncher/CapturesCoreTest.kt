package dev.zlauncher

import dev.zlauncher.core.nativecore.Capture
import dev.zlauncher.core.nativecore.CaptureKind
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.GameKind
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.pods.builtin.captures.CaptureFilter
import dev.zlauncher.pods.builtin.captures.GalleryGroup
import dev.zlauncher.pods.builtin.captures.filtered
import dev.zlauncher.pods.builtin.captures.grouped
import dev.zlauncher.pods.builtin.captures.exportName
import dev.zlauncher.pods.builtin.captures.mimeOf
import dev.zlauncher.pods.builtin.captures.moveTargets
import dev.zlauncher.pods.builtin.captures.next
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The captures of a game (RF-66), through the real Rust library, and the filters of the tab. */
class CapturesCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A screenshot taken during a session goes to its game; one far from any session has none. */
    @Test
    fun screenshotGoesToTheSessionGame() {
        val dir = Files.createTempDirectory("zl-captures-test").toFile()
        File(dir, "Games/gba").apply { mkdirs() }.let { File(it, "Alpha.gba").writeText("x") }
        val core = Core(File(dir, "data").path)
        core.addRoot(File(dir, "Games").path, null)
        core.scan(Quiet)
        val id = core.games("gba").single().id
        core.addManualSession(id, 1_000_000L, 3_600L)
        val shots = File(dir, "Shots").apply { mkdirs() }
        File(shots, "in.png").apply { writeText("x"); setLastModified(1_001_000_000L) }
        File(shots, "out.png").apply { writeText("x"); setLastModified(9_000_000_000L) }
        val scan = core.scanCaptures(listOf(shots.path))
        assertEquals(2u, scan.found)
        assertEquals(1u, scan.onAGame)
        assertEquals("in.png", File(core.captures(id).single().path).name)
        assertNull(core.captures(null).single { it.path.endsWith("out.png") }.gameId)
    }

    /** The filters keep what they say and cycle back to all. */
    @Test
    fun filters() {
        val shot = Capture("/a.png", CaptureKind.SCREENSHOT, 1, null, false, true)
        val video = Capture("/b.mp4", CaptureKind.VIDEO, 2, null, false, false)
        val all = listOf(shot, video)
        assertEquals(listOf(shot), filtered(all, CaptureFilter.SCREENSHOTS))
        assertEquals(listOf(video), filtered(all, CaptureFilter.VIDEOS))
        assertEquals(listOf(shot), filtered(all, CaptureFilter.FAVORITES))
        assertEquals(CaptureFilter.ALL, CaptureFilter.FAVORITES.next())
    }

    /** By game the captures without a game come last; by day they follow the order of the captures. */
    @Test
    fun galleryGroups() {
        val game = GameEntry(1L, "t", "gba", "Game Boy Advance", GameKind.ROM, false, "Alpha", null, null, null, null, false)
        val a = Capture("/a.png", CaptureKind.SCREENSHOT, 200_000, null, false, false)
        val b = Capture("/b.png", CaptureKind.SCREENSHOT, 100_000, 1L, false, false)
        val byGame = grouped(listOf(a, b), mapOf(1L to game), GalleryGroup.GAME, "none") { "d" }
        assertEquals(listOf("Alpha", "none"), byGame.map { it.first })
        val byConsole = grouped(listOf(a, b), mapOf(1L to game), GalleryGroup.CONSOLE, "none") { "d" }
        assertEquals("Game Boy Advance", byConsole.first().first)
        val byDay = grouped(listOf(a, b), emptyMap(), GalleryGroup.DATE, "none") { (it / 100_000).toString() }
        assertEquals(listOf("2", "1"), byDay.map { it.first })
        assertEquals(GalleryGroup.GAME, GalleryGroup.DATE.next())
    }

    /** A capture is shared and saved with the type of its file and under its own name. */
    @Test
    fun shareTypes() {
        assertEquals("image/jpeg", mimeOf(Capture("/s/a.JPG", CaptureKind.SCREENSHOT, 1, null, false, false)))
        assertEquals("image/png", mimeOf(Capture("/s/a.png", CaptureKind.SCREENSHOT, 1, null, false, false)))
        assertEquals("video/webm", mimeOf(Capture("/m/r.webm", CaptureKind.VIDEO, 1, null, false, false)))
        assertEquals("r.mp4", exportName(Capture("/m/r.mp4", CaptureKind.VIDEO, 1, null, false, false)))
    }

    /** The move list leaves out the capture's own game and sorts by title without regard to case. */
    @Test
    fun moveTargetsSkipTheCurrentGame() {
        fun g(id: Long, title: String) = GameEntry(id, title, "gba", "GBA", GameKind.ROM, false, title, null, null, null, null, false)
        val list = moveTargets(listOf(g(1, "beta"), g(2, "Alpha"), g(3, "Gamma")), current = 3)
        assertEquals(listOf(2L, 1L), list.map { it.id })
    }
}
