package dev.zlauncher

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.overlayComboHoldMs
import dev.zlauncher.core.nativecore.RemapButton
import dev.zlauncher.core.nativecore.overlayCombo
import dev.zlauncher.input.REMAP_KEYS
import dev.zlauncher.overlay.trigger.ComboDetector
import dev.zlauncher.overlay.OverlayPermission
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The pad shortcut of the overlays (RF-88): Select and R3 held together long enough, once per hold. */
class OverlayShortcutTest {
    /** The hold of the core's configuration. */
    private val hold = overlayComboHoldMs().toLong()

    /** The keys of the core's combination. */
    private val keys = overlayCombo().mapNotNull { REMAP_KEYS[it] }.toSet()

    /** The combination is Select with the right stick press. */
    @Test
    fun comboIsSelectAndR3() {
        assertTrue(overlayCombo().toSet() == setOf(RemapButton.SELECT, RemapButton.R3))
    }

    /** A quick press of both is left to the game; a long one fires once; letting go starts over. */
    @Test
    fun holdFiresOnce() {
        val combo = ComboDetector(keys, hold)
        assertFalse(combo.onKey(KeyEvent.KEYCODE_BUTTON_SELECT, true, 0))
        assertFalse(combo.onKey(KeyEvent.KEYCODE_BUTTON_THUMBR, true, 10))
        assertFalse(combo.poll(10 + hold - 1))
        assertTrue(combo.poll(10 + hold))
        assertFalse(combo.poll(10 + hold * 2))
        combo.onKey(KeyEvent.KEYCODE_BUTTON_THUMBR, false, 2000)
        assertFalse(combo.poll(5000))
        assertFalse(combo.onKey(KeyEvent.KEYCODE_BUTTON_THUMBR, true, 6000))
        assertTrue(combo.poll(6000 + hold))
    }

    /** One key alone, or another key, never fires; the hold is shorter than a second and a half. */
    @Test
    fun oneKeyIsNotTheShortcut() {
        val combo = ComboDetector(keys, hold)
        combo.onKey(KeyEvent.KEYCODE_BUTTON_THUMBR, true, 0)
        combo.onKey(KeyEvent.KEYCODE_BUTTON_A, true, 0)
        assertFalse(combo.poll(hold * 3))
        assertTrue(hold in 1..1500)
    }

    /** The system lists services in full or short form, joined by colons. */
    @Test
    fun serviceListedInEitherForm() {
        val pkg = "dev.zlauncher"
        val name = "$pkg/$pkg.overlay.OverlayKeyService"
        assertTrue(OverlayPermission.isListed("a/b:$pkg/.overlay.OverlayKeyService", name, pkg))
        assertTrue(OverlayPermission.isListed(name, name, pkg))
        assertFalse(OverlayPermission.isListed("", name, pkg))
    }
}
