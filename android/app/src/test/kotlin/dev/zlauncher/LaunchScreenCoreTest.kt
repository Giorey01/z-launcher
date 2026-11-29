package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.LaunchScreen
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.ui.info.nextScreen
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The screen a game starts on, per game and per console (RF-30, RF-62), through the real Rust library. */
class LaunchScreenCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** The game's choice wins over its console's; automatic on both leaves it to the setting. */
    @Test
    fun gameThenConsoleThenSetting() {
        val dir = Files.createTempDirectory("zl-screen-test").toFile()
        File(dir, "Games/gba").apply { mkdirs() }.let { File(it, "Alpha.gba").writeText("x") }
        val core = Core(File(dir, "data").path)
        core.addRoot(File(dir, "Games").path, null)
        core.scan(Quiet)
        val id = core.games("gba").single().id
        assertNull(core.launchScreenFor(id))
        core.setPlatformLaunchScreen("gba", LaunchScreen.GRID)
        assertEquals(LaunchScreen.GRID, core.launchScreenFor(id))
        core.setGameLaunchScreen(id, LaunchScreen.HERO)
        assertEquals(LaunchScreen.HERO, core.launchScreenFor(id))
        assertEquals(LaunchScreen.GRID, core.launchScreenChoice(id).platform)
        core.setGameLaunchScreen(id, null)
        core.setPlatformLaunchScreen("gba", null)
        assertNull(core.launchScreenFor(id))
    }

    /** A on the Info button goes automatic, hero, grid, and back to automatic. */
    @Test
    fun infoButtonCycles() {
        assertEquals(LaunchScreen.HERO, nextScreen(null))
        assertEquals(LaunchScreen.GRID, nextScreen(LaunchScreen.HERO))
        assertNull(nextScreen(LaunchScreen.GRID))
    }
}
