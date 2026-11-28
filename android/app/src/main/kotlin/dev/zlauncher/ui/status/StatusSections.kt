package dev.zlauncher.ui.status

import android.Manifest
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Bluetooth
import androidx.compose.material.icons.rounded.BluetoothDisabled
import androidx.compose.material.icons.rounded.BrightnessMedium
import androidx.compose.material.icons.rounded.DoNotDisturbOn
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.NotificationsActive
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material.icons.rounded.WifiOff
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.type
import androidx.compose.ui.res.stringResource
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.status.DeviceControls
import dev.zlauncher.status.NotificationFeed
import dev.zlauncher.status.NotificationRow
import dev.zlauncher.status.SystemScreens
import dev.zlauncher.status.stepFraction
import dev.zlauncher.status.stepLevel

/** Wi-Fi and Bluetooth: the state, and the system panel that switches them (Android 10 and later do not let an app do it). */
@Composable
internal fun ConnectivitySection(actions: PanelActions, firstRow: Modifier) {
    val snap = actions.state.snapshot
    val wifiSub = when {
        !snap.wifiOn -> stringResource(R.string.status_wifi_off)
        snap.wifiName != null -> stringResource(R.string.status_wifi_named, snap.wifiName)
        snap.wifiConnected -> stringResource(R.string.status_wifi_connected)
        else -> stringResource(R.string.status_wifi_on)
    }
    StatusRow(
        if (snap.wifiOn) Icons.Rounded.Wifi else Icons.Rounded.WifiOff,
        stringResource(R.string.status_wifi),
        wifiSub,
        firstRow,
    ) { actions.open(SystemScreens.wifi()) }
    val needsLocation = snap.wifiOn && snap.wifiConnected && snap.wifiName == null &&
        !DeviceControls.hasPermission(actions.context, Manifest.permission.ACCESS_FINE_LOCATION)
    if (needsLocation) {
        StatusRow(Icons.Rounded.Lock, stringResource(R.string.status_wifi_name_row), stringResource(R.string.status_wifi_name_why)) {
            actions.askPermission(Manifest.permission.ACCESS_FINE_LOCATION)
        }
    }
    BluetoothRows(actions)
}

/** The Bluetooth row and, when the permission to list devices is missing, the row that asks for it. */
@Composable
private fun BluetoothRows(actions: PanelActions) {
    val on = actions.state.snapshot.bluetoothOn
    val names = actions.state.bluetoothNames
    val sub = when {
        !on -> stringResource(R.string.status_bt_off)
        names.isEmpty() -> stringResource(R.string.status_bt_on)
        else -> stringResource(R.string.status_bt_devices, names.joinToString(", "))
    }
    StatusRow(
        if (on) Icons.Rounded.Bluetooth else Icons.Rounded.BluetoothDisabled,
        stringResource(R.string.status_bluetooth),
        sub,
    ) { actions.open(SystemScreens.bluetooth()) }
    val permission = DeviceControls.bluetoothPermission()
    if (on && permission != null && !DeviceControls.hasPermission(actions.context, permission)) {
        StatusRow(Icons.Rounded.Lock, stringResource(R.string.status_bt_perm_row), stringResource(R.string.status_bt_perm_why)) {
            actions.askPermission(permission)
        }
    }
}

/** Do Not Disturb, brightness and volume. */
@Composable
internal fun SettingsSection(app: AppViewModel, actions: PanelActions) {
    val snap = actions.state.snapshot
    val dndSub = when {
        !snap.dndAllowed -> stringResource(R.string.status_dnd_access)
        snap.dnd -> stringResource(R.string.status_dnd_on)
        else -> stringResource(R.string.status_dnd_off)
    }
    StatusRow(Icons.Rounded.DoNotDisturbOn, stringResource(R.string.status_dnd), dndSub) {
        if (snap.dndAllowed) {
            DeviceControls.setDnd(actions.context, !snap.dnd)
            actions.state.refresh()
        } else {
            actions.open(SystemScreens.dndAccess())
        }
    }
    BrightnessRows(app, actions)
    val volume = snap.volume
    SliderRow(
        Icons.AutoMirrored.Rounded.VolumeUp,
        stringResource(R.string.status_volume),
        if (snap.volumeMax > 0) volume.toFloat() / snap.volumeMax else 0f,
        stringResource(R.string.status_percent, if (snap.volumeMax > 0) volume * PERCENT / snap.volumeMax else 0),
    ) { delta ->
        DeviceControls.setVolume(actions.context, stepLevel(volume, delta, snap.volumeMax))
        app.play(SoundAction.NAVIGATE)
        actions.state.refresh()
    }
}

/** The brightness slider and, while the system brightness cannot be written, the row that asks for that permission. */
@Composable
private fun BrightnessRows(app: AppViewModel, actions: PanelActions) {
    val snap = actions.state.snapshot
    val title = if (snap.canWriteBrightness) R.string.status_brightness else R.string.status_brightness_window
    SliderRow(
        Icons.Rounded.BrightnessMedium,
        stringResource(title),
        snap.brightness,
        stringResource(R.string.status_percent, Math.round(snap.brightness * PERCENT)),
    ) { delta ->
        DeviceControls.setBrightness(actions.context, actions.context.activity()?.window, stepFraction(snap.brightness, delta))
        app.play(SoundAction.NAVIGATE)
        actions.state.refresh()
    }
    if (!snap.canWriteBrightness) {
        StatusRow(Icons.Rounded.Lock, stringResource(R.string.status_brightness_allow), stringResource(R.string.status_brightness_why)) {
            actions.open(SystemScreens.writeSettings(actions.context))
        }
    }
}

/** The notifications: A opens one, X dismisses it; without the access, the row that asks for it. */
@Composable
internal fun NotificationsSection(app: AppViewModel, actions: PanelActions) {
    StatusHeading(stringResource(R.string.status_notifications))
    val rows by NotificationFeed.rows.collectAsState()
    if (!NotificationFeed.granted(actions.context)) {
        StatusRow(
            Icons.Rounded.Notifications,
            stringResource(R.string.status_notifications_access),
            stringResource(R.string.status_notifications_why),
        ) { actions.open(SystemScreens.notificationAccess()) }
    } else if (rows.isEmpty()) {
        StatusNote(stringResource(R.string.status_notifications_none))
    }
    for (row in rows) NotificationItem(app, row)
}

/** One notification: its title, and what it says under it. */
@Composable
private fun NotificationItem(app: AppViewModel, row: NotificationRow) {
    val onKey: (androidx.compose.ui.input.key.KeyEvent) -> Boolean = { event ->
        val dismiss = event.key == Key.ButtonX && row.dismissible
        if (dismiss && event.type == KeyEventType.KeyDown) {
            app.play(SoundAction.BACK)
            NotificationFeed.dismiss(row.key)
        }
        dismiss
    }
    StatusRow(
        Icons.Rounded.NotificationsActive,
        stringResource(R.string.status_notification_row, row.app, row.title).takeIf { row.title.isNotBlank() } ?: row.app,
        row.text.ifBlank { null },
        onKey = onKey,
    ) {
        if (NotificationFeed.open(row.key)) app.overlay = null
    }
}

/** Factor from a fraction to a percentage. */
private const val PERCENT = 100
