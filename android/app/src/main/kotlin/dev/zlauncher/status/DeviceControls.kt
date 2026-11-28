package dev.zlauncher.status

import android.Manifest
import android.app.NotificationManager
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.net.Uri
import android.net.wifi.WifiManager
import android.os.Build
import android.provider.Settings
import android.view.Window
import androidx.core.content.ContextCompat

/** What `WifiManager` reports as the network name when it may not tell it. */
private const val UNKNOWN_SSID = "<unknown ssid>"

/** The device state the status panel shows, read now. */
data class DeviceSnapshot(
    /** The Wi-Fi radio is on. */
    val wifiOn: Boolean,
    /** The name of the network, `null` when not connected or when the system does not tell it. */
    val wifiName: String?,
    /** The Wi-Fi is connected to a network. */
    val wifiConnected: Boolean,
    /** The Bluetooth radio is on. */
    val bluetoothOn: Boolean,
    /** Do Not Disturb is on. */
    val dnd: Boolean,
    /** The user let this app change Do Not Disturb. */
    val dndAllowed: Boolean,
    /** Screen brightness, `0..1`. */
    val brightness: Float,
    /** The user let this app write the system brightness. */
    val canWriteBrightness: Boolean,
    /** Media volume level. */
    val volume: Int,
    /** Highest media volume level. */
    val volumeMax: Int,
)

/** Reads the state of the device controls; each control is a small function so a failure of one stays there. */
object DeviceControls {
    /** Reads everything the panel shows, for the window [window] (whose brightness is the fallback). */
    fun read(context: Context, window: Window?): DeviceSnapshot {
        val audio = context.getSystemService(AudioManager::class.java)
        val wifi = context.getSystemService(WifiManager::class.java)
        return DeviceSnapshot(
            wifiOn = wifi?.isWifiEnabled == true,
            wifiName = wifiName(context, wifi),
            wifiConnected = wifiConnected(wifi),
            bluetoothOn = bluetoothAdapter(context)?.isEnabled == true,
            dnd = dndOn(context),
            dndAllowed = dndAllowed(context),
            brightness = brightness(context, window),
            canWriteBrightness = Settings.System.canWrite(context),
            volume = audio.getStreamVolume(AudioManager.STREAM_MUSIC),
            volumeMax = audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC),
        )
    }

    /** Whether the Wi-Fi is associated with a network. */
    @Suppress("DEPRECATION")
    private fun wifiConnected(wifi: WifiManager?): Boolean = wifi?.connectionInfo?.networkId?.let { it != -1 } == true

    /** The network name, only when the location permission lets the system tell it. */
    @Suppress("DEPRECATION")
    private fun wifiName(context: Context, wifi: WifiManager?): String? {
        val allowed = hasPermission(context, Manifest.permission.ACCESS_FINE_LOCATION)
        val ssid = if (allowed) wifi?.connectionInfo?.ssid?.trim('"') else null
        return ssid?.takeUnless { it.isBlank() || it == UNKNOWN_SSID }
    }

    /** The Bluetooth adapter, `null` on a device without one. */
    fun bluetoothAdapter(context: Context): BluetoothAdapter? = context.getSystemService(BluetoothManager::class.java)?.adapter

    /** Whether Do Not Disturb is on (the interruptions are filtered). */
    private fun dndOn(context: Context): Boolean =
        context.getSystemService(NotificationManager::class.java).currentInterruptionFilter.let {
            it != NotificationManager.INTERRUPTION_FILTER_ALL && it != NotificationManager.INTERRUPTION_FILTER_UNKNOWN
        }

    /** Whether this app may change Do Not Disturb. */
    fun dndAllowed(context: Context): Boolean = context.getSystemService(NotificationManager::class.java).isNotificationPolicyAccessGranted

    /** Turns Do Not Disturb on (priority only) or off; the caller checks [dndAllowed] first. */
    fun setDnd(context: Context, on: Boolean) {
        val filter = if (on) NotificationManager.INTERRUPTION_FILTER_PRIORITY else NotificationManager.INTERRUPTION_FILTER_ALL
        context.getSystemService(NotificationManager::class.java).setInterruptionFilter(filter)
    }

    /** The brightness `0..1`: the system one when it can be written, else the window's, else the system one. */
    private fun brightness(context: Context, window: Window?): Float {
        val override = window?.attributes?.screenBrightness ?: -1f
        if (!Settings.System.canWrite(context) && override >= 0f) return override
        val value = Settings.System.getInt(context.contentResolver, Settings.System.SCREEN_BRIGHTNESS, MAX_SYSTEM_BRIGHTNESS / 2)
        return brightnessFractionOf(value)
    }

    /** Sets the brightness: in the system setting when allowed (manual mode), else on the [window] alone. */
    fun setBrightness(context: Context, window: Window?, fraction: Float) {
        if (Settings.System.canWrite(context)) {
            val resolver = context.contentResolver
            Settings.System.putInt(resolver, Settings.System.SCREEN_BRIGHTNESS_MODE, Settings.System.SCREEN_BRIGHTNESS_MODE_MANUAL)
            Settings.System.putInt(resolver, Settings.System.SCREEN_BRIGHTNESS, systemBrightnessOf(fraction))
        } else if (window != null) {
            val attributes = window.attributes
            attributes.screenBrightness = windowBrightnessOf(fraction)
            window.attributes = attributes
        }
    }

    /** Sets the media volume level, without the system's volume bar. */
    fun setVolume(context: Context, level: Int) {
        context.getSystemService(AudioManager::class.java).setStreamVolume(AudioManager.STREAM_MUSIC, level, 0)
    }

    /** Whether [permission] is granted to this app. */
    fun hasPermission(context: Context, permission: String): Boolean =
        ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED

    /** The permission that lets the app list connected Bluetooth devices, `null` before Android 12 (not needed). */
    fun bluetoothPermission(): String? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Manifest.permission.BLUETOOTH_CONNECT else null

    /** The Bluetooth profiles whose connected devices the panel lists. */
    val PROFILES: List<Int> = listOf(BluetoothProfile.A2DP, BluetoothProfile.HEADSET)
}

/** The system screens the status panel sends the user to, for what an app cannot do itself. */
object SystemScreens {
    /** The system panel with the Wi-Fi switch and the networks (Android 10 and later cannot switch the radio directly). */
    fun wifi(): Intent =
        Intent(if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) Settings.Panel.ACTION_WIFI else Settings.ACTION_WIFI_SETTINGS)

    /** The system screen with the Bluetooth switch and devices. */
    fun bluetooth(): Intent = Intent(Settings.ACTION_BLUETOOTH_SETTINGS)

    /** The system screen where the user lets the app change Do Not Disturb. */
    fun dndAccess(): Intent = Intent(Settings.ACTION_NOTIFICATION_POLICY_ACCESS_SETTINGS)

    /** The system screen where the user lets the app write the system brightness. */
    fun writeSettings(context: Context): Intent =
        Intent(Settings.ACTION_MANAGE_WRITE_SETTINGS, Uri.parse("package:${context.packageName}"))

    /** The system screen where the user lets the app read the notifications. */
    fun notificationAccess(): Intent = Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)
}
