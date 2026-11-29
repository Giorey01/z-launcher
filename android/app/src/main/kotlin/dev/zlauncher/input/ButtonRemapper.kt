package dev.zlauncher.input

import android.view.InputDevice
import android.view.KeyEvent
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.core.nativecore.Remap
import dev.zlauncher.core.nativecore.RemapButton
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** The Android key code of each button the remapping knows. */
internal val REMAP_KEYS: Map<RemapButton, Int> = mapOf(
    RemapButton.A to KeyEvent.KEYCODE_BUTTON_A,
    RemapButton.B to KeyEvent.KEYCODE_BUTTON_B,
    RemapButton.X to KeyEvent.KEYCODE_BUTTON_X,
    RemapButton.Y to KeyEvent.KEYCODE_BUTTON_Y,
    RemapButton.L1 to KeyEvent.KEYCODE_BUTTON_L1,
    RemapButton.R1 to KeyEvent.KEYCODE_BUTTON_R1,
    RemapButton.L2 to KeyEvent.KEYCODE_BUTTON_L2,
    RemapButton.R2 to KeyEvent.KEYCODE_BUTTON_R2,
    RemapButton.START to KeyEvent.KEYCODE_BUTTON_START,
    RemapButton.SELECT to KeyEvent.KEYCODE_BUTTON_SELECT,
    RemapButton.L3 to KeyEvent.KEYCODE_BUTTON_THUMBL,
    RemapButton.R3 to KeyEvent.KEYCODE_BUTTON_THUMBR,
)

/** The button of an Android key code, `null` for a key the remapping does not move. */
internal fun buttonOf(keyCode: Int): RemapButton? = REMAP_KEYS.entries.firstOrNull { it.value == keyCode }?.key

/** The key of a controller in the core: its USB ids when it has them, else its name. */
internal fun controllerKey(vendorId: Int, productId: Int, name: String): String =
    if (vendorId != 0 || productId != 0) "%04x:%04x".format(vendorId, productId) else "name:" + name.trim()

/** The key codes [moved] turns into others: physical key code to the key code the launcher sees. */
internal fun tableOf(moved: List<Remap>): Map<Int, Int> = moved.mapNotNull { r ->
    val from = REMAP_KEYS[r.physical] ?: return@mapNotNull null
    val to = REMAP_KEYS[r.logical] ?: return@mapNotNull null
    from to to
}.toMap()

/** [event] with its key code replaced by the one [table] gives, or itself when the key is not moved. */
internal fun remapped(event: KeyEvent, table: Map<Int, Int>): KeyEvent {
    val to = table[event.keyCode] ?: return event
    return KeyEvent(
        event.downTime, event.eventTime, event.action, to, event.repeatCount, event.metaState,
        event.deviceId, event.scanCode, event.flags, event.source,
    )
}

/** The controller a key came from, as the settings page names it. */
data class PadDevice(
    /** Its key in the core. */
    val key: String,
    /** Its name. */
    val name: String,
)

/**
 * The button remapping of each controller (RF-38), applied to every key the launcher reads. The table of a controller
 * is read from the core off the main thread the first time the controller is seen; until then its keys pass as they
 * are. While [capturing] is set, the next button pressed is handed to it as the physical button, before any mapping.
 */
class ButtonRemapper(private val scope: CoroutineScope, private val load: suspend (String) -> List<Remap>) {
    /** The tables read so far, by controller key. */
    private val tables = mutableStateMapOf<String, Map<Int, Int>>()

    /** The controllers whose table is being read. */
    private val loading = HashSet<String>()

    /** The controller used last, for the settings page. */
    var lastDevice by mutableStateOf<PadDevice?>(null)
        private set

    /** Waits for the next button: it gets the physical button and the controller it came from. */
    var capturing by mutableStateOf<((RemapButton, PadDevice) -> Unit)?>(null)
        private set

    /** The role the capture is for, for the page that shows the prompt. */
    var captureFor by mutableStateOf<RemapButton?>(null)
        private set

    /** Waits for the next button to give [role]; [onButton] gets the physical button and its controller. */
    fun capture(role: RemapButton, onButton: (RemapButton, PadDevice) -> Unit) {
        captureFor = role
        capturing = onButton
    }

    /** The table of [key] as read, empty until it is. */
    fun tableOf(key: String): Map<Int, Int> = tables[key].orEmpty()

    /** Reads the table of [key] again (after the settings changed it). */
    fun reload(key: String) {
        loading.remove(key)
        tables.remove(key)
        prepare(key)
    }

    /** Starts reading the table of [key] unless it is read or being read. */
    private fun prepare(key: String) {
        if (key in tables || !loading.add(key)) return
        scope.launch {
            val moved = runCatching { load(key) }.getOrDefault(emptyList())
            tables[key] = tableOf(moved)
            loading.remove(key)
        }
    }

    /** Whether [event] was taken by a capture (a button press while one waits); its key-up is taken too. */
    fun captures(event: KeyEvent): Boolean {
        val callback = capturing
        val button = buttonOf(event.keyCode)
        if (callback == null || button == null) return false
        if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
            capturing = null
            captureFor = null
            callback(button, deviceOf(event.device))
        }
        return true
    }

    /** [event] as the launcher should read it: its controller's remapping applied. */
    fun map(event: KeyEvent): KeyEvent {
        val device = event.device?.takeIf { it.sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD }
            ?: return event
        val pad = deviceOf(device)
        if (lastDevice != pad) lastDevice = pad
        prepare(pad.key)
        return remapped(event, tables[pad.key].orEmpty())
    }

    /** The key and name of [device]. */
    private fun deviceOf(device: InputDevice?): PadDevice =
        if (device == null) PadDevice("name:", "") else PadDevice(controllerKey(device.vendorId, device.productId, device.name), device.name)
}
