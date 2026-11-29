package dev.zlauncher

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.RemapButton
import dev.zlauncher.input.buttonOf
import dev.zlauncher.input.controllerKey
import dev.zlauncher.input.tableOf
import dev.zlauncher.ui.settings.buttonName
import dev.zlauncher.ui.settings.physicalFor
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The button remapping per controller (RF-38), through the real Rust library. */
class ButtonRemapTest {
    /** An empty core in a temporary folder. */
    private fun core(): Core = Core(Files.createTempDirectory("zl-remap-test").resolve("data").toString())

    /** Giving B the role of A swaps them in the key table; the page says which button gives each role. */
    @Test
    fun swapBecomesKeyTable() {
        val core = core()
        val key = controllerKey(0x045e, 0x028e, "Xbox Controller")
        assertEquals("045e:028e", key)
        val moved = core.assignButton(key, RemapButton.B, RemapButton.A)
        val table = tableOf(moved)
        assertEquals(KeyEvent.KEYCODE_BUTTON_A, table[KeyEvent.KEYCODE_BUTTON_B])
        assertEquals(KeyEvent.KEYCODE_BUTTON_B, table[KeyEvent.KEYCODE_BUTTON_A])
        assertEquals(RemapButton.B, physicalFor(RemapButton.A, table))
        assertEquals(RemapButton.X, physicalFor(RemapButton.X, table))
        assertEquals(moved.toSet(), core.controllerRemap(key).toSet())
        core.resetControllerRemap(key)
        assertTrue(core.controllerRemap(key).isEmpty())
    }

    /** A pad without USB ids is keyed by its name; the thumb buttons and the bumpers have their key codes and names. */
    @Test
    fun keysAndNames() {
        assertEquals("name:Built-in pad", controllerKey(0, 0, " Built-in pad "))
        assertEquals(RemapButton.L3, buttonOf(KeyEvent.KEYCODE_BUTTON_THUMBL))
        assertNull(buttonOf(KeyEvent.KEYCODE_DPAD_UP))
        assertEquals("LB", buttonName(RemapButton.L1))
        assertEquals("A", buttonName(RemapButton.A))
    }
}
