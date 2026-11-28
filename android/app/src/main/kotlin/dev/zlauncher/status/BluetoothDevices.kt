package dev.zlauncher.status

import android.bluetooth.BluetoothProfile
import android.content.Context

/**
 * The names of the Bluetooth devices connected through the audio profiles, kept up to date through the profile
 * proxies of the system. It needs the `BLUETOOTH_CONNECT` permission on Android 12 and later; without it
 * nothing is listed. [onChange] gets the names (without duplicates) every time a profile reports them.
 */
class BluetoothDevices(private val context: Context, private val onChange: (List<String>) -> Unit) {
    /** The open proxies by profile, to close them. */
    private val proxies = HashMap<Int, BluetoothProfile>()

    /** The names each profile reported. */
    private val names = HashMap<Int, List<String>>()

    /** Opens the proxies of the profiles listed in [DeviceControls.PROFILES]. */
    fun start() {
        val adapter = DeviceControls.bluetoothAdapter(context) ?: return
        val permission = DeviceControls.bluetoothPermission()
        if (permission != null && !DeviceControls.hasPermission(context, permission)) return
        for (profile in DeviceControls.PROFILES) {
            adapter.getProfileProxy(context, listener(profile), profile)
        }
    }

    /** Closes the proxies. */
    fun stop() {
        val adapter = DeviceControls.bluetoothAdapter(context)
        proxies.forEach { (profile, proxy) -> adapter?.closeProfileProxy(profile, proxy) }
        proxies.clear()
        names.clear()
    }

    /** The listener of [profile]: it stores the proxy and reports the connected devices. */
    private fun listener(profile: Int) = object : BluetoothProfile.ServiceListener {
        /** The proxy is ready: read the devices. */
        override fun onServiceConnected(p: Int, proxy: BluetoothProfile) {
            proxies[profile] = proxy
            names[profile] = connectedNames(proxy)
            onChange(names.values.flatten().distinct())
        }

        /** The proxy is gone: its devices are no longer listed. */
        override fun onServiceDisconnected(p: Int) {
            proxies.remove(profile)
            names.remove(profile)
            onChange(names.values.flatten().distinct())
        }
    }

    /** The names of the devices connected on [proxy]; a refusal of the system lists none. */
    private fun connectedNames(proxy: BluetoothProfile): List<String> = try {
        proxy.connectedDevices.mapNotNull { it.name }
    } catch (_: SecurityException) {
        emptyList()
    }
}
