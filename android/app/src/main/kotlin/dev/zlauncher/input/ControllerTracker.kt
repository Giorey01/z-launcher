package dev.zlauncher.input

import android.view.InputDevice
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.core.nativecore.glyphFamily
import dev.zlauncher.ui.glyphs.GlyphFamily

/**
 * Which controller was used last, as a glyph family: the hints follow it when the setting is Automatic. The family of
 * a device comes from the core (vendor id, product id and name against the rules of `data/controllers.json`).
 */
object ControllerTracker {
    /** Sources a controller reports; a keyboard or a touch screen does not change the hints. */
    private const val PAD_SOURCES = InputDevice.SOURCE_GAMEPAD or InputDevice.SOURCE_JOYSTICK or InputDevice.SOURCE_DPAD

    /** The family of the controller used last (Xbox until one is used: also the built-in pad of the AYN Thor). */
    var family by mutableStateOf(GlyphFamily.XBOX)
        private set

    /** The family of each device already looked up, by device id. */
    private val known = HashMap<Int, GlyphFamily>()

    /** Notes that [device] was just used; a device that is not a controller is ignored. */
    fun note(device: InputDevice?) {
        if (device == null || device.sources and PAD_SOURCES == 0) return
        val found = known.getOrPut(device.id) { familyOf(device) }
        if (found != family) family = found
    }

    /** Takes the first controller that is connected at start-up, so the hints are right before any button is pressed. */
    fun scan() {
        InputDevice.getDeviceIds().asSequence().mapNotNull { InputDevice.getDevice(it) }
            .firstOrNull { it.sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD }
            ?.let(::note)
    }

    /** Asks the core for the family of [device]. */
    private fun familyOf(device: InputDevice): GlyphFamily =
        glyphFamily(device.vendorId.toUInt(), device.productId.toUInt(), device.name).toPad()
}
