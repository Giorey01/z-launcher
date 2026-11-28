package dev.zlauncher.ui.status

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import dev.zlauncher.status.BluetoothDevices
import dev.zlauncher.status.DeviceControls
import dev.zlauncher.status.DeviceSnapshot
import dev.zlauncher.status.NotificationFeed
import kotlinx.coroutines.delay

/** How often the panel reads the device again while it is open, in milliseconds (the user may change a setting elsewhere). */
private const val REFRESH_MS = 1000L

/** The state the status panel shows, with a way to read it again. */
class StatusState(
    /** The device controls as last read. */
    val snapshot: DeviceSnapshot,
    /** Names of the connected Bluetooth devices. */
    val bluetoothNames: List<String>,
    /** Counts the reads, so permission checks done in composition run again after each one. */
    val tick: Int,
    /** Reads the device now, after the user changed a control, so the panel answers without waiting for the next read. */
    val refresh: () -> Unit,
)

/** The activity behind [this] context, `null` when there is none. */
fun Context.activity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.activity()
    else -> null
}

/**
 * The status of the device, read when the panel opens and every second while it is open; it also follows the
 * connected Bluetooth devices and wakes the notification listener if the user allowed it.
 */
@Composable
fun rememberStatusState(): StatusState {
    val context = LocalContext.current
    val window = context.activity()?.window
    var snapshot by remember { mutableStateOf(DeviceControls.read(context, window)) }
    var tick by remember { mutableIntStateOf(0) }
    var bluetooth by remember { mutableStateOf(emptyList<String>()) }
    DisposableEffect(context) {
        val devices = BluetoothDevices(context) { bluetooth = it }
        devices.start()
        NotificationFeed.rebind(context)
        onDispose { devices.stop() }
    }
    LaunchedEffect(context) {
        while (true) {
            delay(REFRESH_MS)
            snapshot = DeviceControls.read(context, window)
            tick++
        }
    }
    return StatusState(snapshot, bluetooth, tick) { snapshot = DeviceControls.read(context, window) }
}
