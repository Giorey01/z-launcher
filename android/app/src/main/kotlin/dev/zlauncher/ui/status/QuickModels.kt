package dev.zlauncher.ui.status

import android.Manifest
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.VolumeDown
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.Bluetooth
import androidx.compose.material.icons.rounded.BluetoothDisabled
import androidx.compose.material.icons.rounded.BrightnessHigh
import androidx.compose.material.icons.rounded.BrightnessLow
import androidx.compose.material.icons.rounded.DoNotDisturbOn
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.Smartphone
import androidx.compose.material.icons.rounded.Tablet
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.material.icons.rounded.WifiOff
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ScreenMode
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Screen
import dev.zlauncher.status.DeviceControls
import dev.zlauncher.status.NotificationFeed
import dev.zlauncher.status.NotificationRow
import dev.zlauncher.status.SystemScreens
import dev.zlauncher.status.ageOf
import dev.zlauncher.status.stepFraction
import dev.zlauncher.status.stepLevel
import dev.zlauncher.ui.theme.LocalZTheme

/**
 * The five toggles of the top row: Wi-Fi and Bluetooth (they open the system panel: Android 10 and later do not let
 * an app switch the radios), Do Not Disturb, the screen mode (dual or single) and the launcher's settings.
 */
@Composable
internal fun quickToggles(app: AppViewModel, actions: PanelActions): List<QuickToggle> {
    val snap = actions.state.snapshot
    val dual = LocalZTheme.current.settings.screenMode == ScreenMode.DUAL
    val screenMode = stringResource(if (dual) R.string.st_dual else R.string.st_single)
    return listOf(
        QuickToggle(
            if (snap.wifiOn) Icons.Rounded.Wifi else Icons.Rounded.WifiOff,
            snap.wifiOn,
            stringResource(R.string.status_wifi) + ": " + wifiCaption(actions),
        ) {
            actions.open(SystemScreens.wifi())
        },
        QuickToggle(
            if (snap.bluetoothOn) Icons.Rounded.Bluetooth else Icons.Rounded.BluetoothDisabled,
            snap.bluetoothOn,
            stringResource(R.string.status_bluetooth) + ": " + bluetoothCaption(actions),
        ) { actions.open(SystemScreens.bluetooth()) },
        QuickToggle(Icons.Rounded.DoNotDisturbOn, snap.dnd, stringResource(R.string.status_dnd) + ": " + dndCaption(actions)) { toggleDnd(actions) },
        QuickToggle(
            if (dual) Icons.Rounded.Tablet else Icons.Rounded.Smartphone,
            dual,
            stringResource(R.string.st_screen_mode) + ": " + screenMode,
        ) { app.settings.change { it.setScreenMode(if (dual) ScreenMode.SINGLE else ScreenMode.DUAL) } },
        QuickToggle(Icons.Rounded.Settings, false, stringResource(R.string.menu_settings)) { app.open(Screen.Settings) },
    )
}

/** What the Wi-Fi is doing, and that A opens its system panel. */
@Composable
private fun wifiCaption(actions: PanelActions): String {
    val snap = actions.state.snapshot
    return when {
        !snap.wifiOn -> stringResource(R.string.status_wifi_off)
        snap.wifiName != null -> stringResource(R.string.status_wifi_named, snap.wifiName)
        snap.wifiConnected -> stringResource(R.string.status_wifi_connected)
        else -> stringResource(R.string.status_wifi_on)
    }
}

/** What the Bluetooth is doing, and that A opens its settings. */
@Composable
private fun bluetoothCaption(actions: PanelActions): String {
    val names = actions.state.bluetoothNames
    return when {
        !actions.state.snapshot.bluetoothOn -> stringResource(R.string.status_bt_off)
        names.isEmpty() -> stringResource(R.string.status_bt_on)
        else -> stringResource(R.string.status_bt_devices, names.joinToString(", "))
    }
}

/** What Do Not Disturb is doing, and what A does. */
@Composable
private fun dndCaption(actions: PanelActions): String {
    val snap = actions.state.snapshot
    return when {
        !snap.dndAllowed -> stringResource(R.string.status_dnd_access)
        snap.dnd -> stringResource(R.string.status_dnd_on)
        else -> stringResource(R.string.status_dnd_off)
    }
}

/** Do Not Disturb on or off; without the access, the system screen where the user allows it. */
private fun toggleDnd(actions: PanelActions) {
    val snap = actions.state.snapshot
    if (snap.dndAllowed) {
        DeviceControls.setDnd(actions.context, !snap.dnd)
        actions.state.refresh()
    } else {
        actions.open(SystemScreens.dndAccess())
    }
}

/**
 * Brightness and volume. Brightness acts on the system setting when the user allowed it; else on the window that
 * shows the panel, which is the display the user is looking at (on the Thor a window brightness set from the window
 * of the display with the game landed on the game's display, see `ScreenActivity.applyNowPlaying`).
 */
@Composable
internal fun quickSliders(app: AppViewModel, actions: PanelActions): List<QuickSlider> {
    val snap = actions.state.snapshot
    val window = actions.context.activity()?.window
    val setBrightness = { fraction: Float ->
        DeviceControls.setBrightness(actions.context, window, fraction)
        actions.state.refresh()
    }
    val setVolume = { level: Int ->
        DeviceControls.setVolume(actions.context, level)
        actions.state.refresh()
    }
    val max = snap.volumeMax
    return listOf(
        QuickSlider(Icons.Rounded.BrightnessLow, Icons.Rounded.BrightnessHigh, snap.brightness, { delta ->
            setBrightness(stepFraction(snap.brightness, delta))
            app.play(if (delta > 0) SoundAction.SLIDER_INCREASE else SoundAction.SLIDER_DECREASE)
        }, setBrightness),
        QuickSlider(
            Icons.AutoMirrored.Rounded.VolumeDown,
            Icons.AutoMirrored.Rounded.VolumeUp,
            if (max > 0) snap.volume.toFloat() / max else 0f,
            { delta ->
                setVolume(stepLevel(snap.volume, delta, max))
                app.play(if (delta > 0) SoundAction.SLIDER_INCREASE else SoundAction.SLIDER_DECREASE)
            },
            { fraction -> setVolume(Math.round(fraction.coerceIn(0f, 1f) * max)) },
        ),
    )
}

/** A row that asks for a permission: what it is called, why, and what A does. */
private class AskRow(val title: Int, val why: Int, val run: () -> Unit)

/** The permission rows the user needs now: the network name, the Bluetooth devices, the system brightness, the notification access. */
private fun askRows(actions: PanelActions): List<AskRow> {
    val snap = actions.state.snapshot
    val context = actions.context
    val rows = ArrayList<AskRow>()
    val location = Manifest.permission.ACCESS_FINE_LOCATION
    val nameHidden = snap.wifiOn && snap.wifiConnected && snap.wifiName == null
    if (nameHidden && !DeviceControls.hasPermission(context, location)) {
        rows.add(AskRow(R.string.status_wifi_name_row, R.string.status_wifi_name_why) { actions.askPermission(location) })
    }
    val bluetooth = DeviceControls.bluetoothPermission()
    if (snap.bluetoothOn && bluetooth != null && !DeviceControls.hasPermission(context, bluetooth)) {
        rows.add(AskRow(R.string.status_bt_perm_row, R.string.status_bt_perm_why) { actions.askPermission(bluetooth) })
    }
    if (!snap.canWriteBrightness) {
        rows.add(AskRow(R.string.status_brightness_allow, R.string.status_brightness_why) { actions.open(SystemScreens.writeSettings(context)) })
    }
    if (!NotificationFeed.granted(context)) {
        rows.add(AskRow(R.string.status_notifications_access, R.string.status_notifications_why) { actions.open(SystemScreens.notificationAccess()) })
    }
    return rows
}

/** The list under the sliders: first the rows that ask for a permission, only while the user needs it, then the notifications. */
@Composable
internal fun quickEntries(app: AppViewModel, actions: PanelActions, rows: List<NotificationRow>): List<QuickEntry> {
    val asks = askRows(actions).map { QuickEntry(Icons.Rounded.Lock, null, stringResource(it.title), stringResource(it.why), null, it.run) }
    val now = System.currentTimeMillis()
    return asks + rows.map { notificationEntry(app, it, now) }
}

/** The card of one notification: A opens it (and closes the panel), X dismisses it. */
@Composable
private fun notificationEntry(app: AppViewModel, row: NotificationRow, now: Long): QuickEntry = QuickEntry(
    Icons.Rounded.Notifications,
    row.packageName.ifBlank { null },
    row.title.ifBlank { row.app },
    row.text.ifBlank { null },
    ageOf(now, row.postedAt),
    { if (NotificationFeed.open(row.key)) app.overlay = null },
    row.key.takeIf { row.dismissible },
)
