package dev.zlauncher.perf.shizuku

import android.content.ComponentName
import android.content.Context
import android.content.ServiceConnection
import android.os.IBinder
import android.os.SystemClock
import android.util.Log
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.perf.PerfWire
import dev.zlauncher.perf.PrivilegedReadings
import dev.zlauncher.perf.RawSample
import dev.zlauncher.saves.shizuku.ShizukuClient
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import rikka.shizuku.Shizuku

/** How long a call waits for the reading service to start, in milliseconds. */
private const val BIND_TIMEOUT_MS = 6_000L

/** After a start that did not answer in time, how long before the next try, in milliseconds. */
private const val RETRY_AFTER_MS = 30_000L

/** Version of the reading service; bump it when the AIDL changes so Shizuku restarts the old process. */
private const val SERVICE_VERSION = 1

/** Tag of the log lines about the reading service. */
private const val TAG = "ZlPerf"

/**
 * The launcher's side of the reading service of the performance Pod: starts [PerfProbeService] through Shizuku in a process of
 * its own (apart from the file service of the saves) and keeps the connection while the recording lasts. Starting it blocks
 * up to [BIND_TIMEOUT_MS], so call it from the sampler's thread, never from the main one.
 */
class PerfShizuku(private val context: Context, private val shizuku: ShizukuClient) {
    /** The connected service, or `null`. */
    @Volatile
    private var service: IPerfService? = null

    /** Notifies a waiting call when the connection changes. */
    @Volatile
    private var connected = CountDownLatch(1)

    /** When the last start failed, on the elapsed-time clock; 0 when none did. */
    @Volatile
    private var failedAtMs = 0L

    /** Whether the route of the dumps was logged for this connection. */
    private var routeLogged = false

    /** The connection to the service. */
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            service = IPerfService.Stub.asInterface(binder)
            connected.countDown()
        }

        override fun onServiceDisconnected(name: ComponentName) {
            service = null
            connected = CountDownLatch(1)
        }
    }

    /** How Shizuku starts the service: its own process, which ends with the app's. */
    private val args: Shizuku.UserServiceArgs by lazy {
        Shizuku.UserServiceArgs(ComponentName(context.packageName, PerfProbeService::class.java.name))
            .processNameSuffix("perf")
            .daemon(false)
            .version(SERVICE_VERSION)
    }

    /** Whether Shizuku is running and the launcher is allowed to use it. */
    fun ready(): Boolean = shizuku.state() == ShizukuState.READY

    /** The reading service, started if needed; `null` when Shizuku is not ready or the service did not start (a new try comes after a pause). */
    fun service(): IPerfService? {
        val waiting = failedAtMs != 0L && SystemClock.elapsedRealtime() - failedAtMs < RETRY_AFTER_MS
        if (service == null && !waiting && ready()) bind()
        return service
    }

    /** Asks Shizuku to start the service and waits for the connection. */
    private fun bind() {
        val latch = connected
        val started = runCatching { Shizuku.bindUserService(args, connection) }.isSuccess
        if (started) latch.await(BIND_TIMEOUT_MS, TimeUnit.MILLISECONDS)
        failedAtMs = if (service == null) SystemClock.elapsedRealtime() else 0L
    }

    /** Stops the service and its process (the recording is over): an idle process is not left running between games. */
    fun release() {
        if (service == null) return
        runCatching { Shizuku.unbindUserService(args, connection, true) }
        service = null
        connected = CountDownLatch(1)
        routeLogged = false
    }

    /** The readings as the sampler asks for them, over the connection. */
    val readings: PrivilegedReadings = object : PrivilegedReadings {
        override fun layers(): String? = service()?.layers()?.ifEmpty { null }.also { logRouteOnce() }

        override fun sample(layer: String?, maxZones: Int): RawSample? =
            service()?.sample(layer.orEmpty(), maxZones)?.let { PerfWire.decode(it) }
    }

    /** Logs which way the SurfaceFlinger dumps came, once per connection: the thing to check on a new device. */
    private fun logRouteOnce() {
        if (routeLogged) return
        routeLogged = true
        Log.i(TAG, "SurfaceFlinger dump route: ${runCatching { service?.route() }.getOrNull()}")
    }
}
