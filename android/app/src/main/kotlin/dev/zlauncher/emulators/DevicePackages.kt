package dev.zlauncher.emulators

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import dev.zlauncher.core.nativecore.EmulatorPackage

/** What the emulator manager reads from the device. */
object DevicePackages {
    /**
     * The apps this launcher can see, with their version. Android only shows the apps with a launcher
     * activity (the manifest asks for no more), which is what an emulator has; an emulator that hides from
     * the list counts as not installed.
     */
    fun read(context: Context): List<EmulatorPackage> =
        context.packageManager.getInstalledPackages(0).map {
            EmulatorPackage(it.packageName, it.versionName, it.longVersionCode)
        }

    /** Whether the device is on an unmetered Wi-Fi network: the only place a check runs by itself. */
    fun onUnmeteredWifi(context: Context): Boolean {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val caps = manager.getNetworkCapabilities(manager.activeNetwork) ?: return false
        return caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) &&
            caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
    }
}
