package dev.zlauncher.core

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities

/** What the app knows about the connection, for the core's "download only on an unmetered connection" rule. */
object Connection {
    /**
     * Whether the active network is unmetered (Wi-Fi, ethernet). With no network it is `false`; the core then leaves
     * the sources that need the internet out of a run, which would have failed anyway. The core decides what to do
     * with the answer.
     */
    fun unmetered(context: Context): Boolean {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val caps = manager?.getNetworkCapabilities(manager.activeNetwork)
        return caps?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) == true
    }
}
