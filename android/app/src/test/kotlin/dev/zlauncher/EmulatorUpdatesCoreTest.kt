package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.EmulatorPackage
import dev.zlauncher.core.nativecore.UpdateMode
import dev.zlauncher.core.nativecore.UpdateProblem
import dev.zlauncher.core.nativecore.UpdateState
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The emulator manager's data and settings through the real Rust library (RF-12). */
class EmulatorUpdatesCoreTest {
    /** A core over an empty data folder. */
    private fun core(): Core = Core(File(Files.createTempDirectory("zl-emu-test").toFile(), "data").path)

    /** Reading only the saved answers lists the emulators with a source and touches no network. */
    @Test
    fun theSavedListNamesTheEmulatorsWithASource() {
        val installed = listOf(EmulatorPackage("org.azahar_emu.azahar", "2126.0", 1L))
        val list = core().emulatorUpdates(installed, UpdateMode.CACHED)
        val azahar = list.single { it.emulatorId == "azahar" }
        assertEquals("2126.0", azahar.installedVersion)
        assertEquals(UpdateState.UNKNOWN, azahar.state)
        assertEquals(UpdateProblem.NOT_CHECKED, azahar.problem)
        assertTrue(azahar.verified)
        assertTrue(list.any { it.emulatorId == "retroarch" })
        assertTrue(list.none { it.emulatorId == "ppsspp" })
    }

    /** The installed emulators come before the ones that are not installed. */
    @Test
    fun installedEmulatorsAreListedFirst() {
        val installed = listOf(EmulatorPackage("com.flycast.emulator", "2.6", 1L))
        val list = core().emulatorUpdates(installed, UpdateMode.CACHED)
        assertEquals("flycast", list.first().emulatorId)
        assertNotNull(list.first().installedVersion)
    }

    /** The daily check is off until the user turns it on, and then it is due. */
    @Test
    fun theDailyCheckIsOffByDefault() {
        val core = core()
        assertFalse(core.emulatorAutoCheck())
        assertFalse(core.emulatorUpdatesDue())
        core.setEmulatorAutoCheck(true)
        assertTrue(core.emulatorAutoCheck())
        assertTrue(core.emulatorUpdatesDue())
    }
}
