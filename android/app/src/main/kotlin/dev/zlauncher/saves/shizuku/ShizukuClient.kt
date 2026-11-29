package dev.zlauncher.saves.shizuku

import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.net.Uri
import android.os.IBinder
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.saves.SavePaths
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import rikka.shizuku.Shizuku

/** Package of the Shizuku app. */
private const val SHIZUKU_PACKAGE = "moe.shizuku.privileged.api"

/** How long a call waits for the file service to start, in milliseconds. */
private const val BIND_TIMEOUT_MS = 6_000L

/** Request code of the permission dialog of Shizuku. */
private const val PERMISSION_REQUEST = 4_301

/** Version of the file service; bump it when the AIDL changes so Shizuku restarts the old process. */
private const val SERVICE_VERSION = 2

/** Opens the Shizuku app (the page to download it when it is not installed). */
fun openShizukuApp(context: Context) {
    val launch = context.packageManager.getLaunchIntentForPackage(SHIZUKU_PACKAGE)
    val intent = launch ?: Intent(Intent.ACTION_VIEW, Uri.parse(SHIZUKU_DOWNLOAD_URL))
    runCatching { context.startActivity(intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}

/** Where Shizuku is downloaded. */
private const val SHIZUKU_DOWNLOAD_URL = "https://shizuku.rikka.app/download/"

/**
 * The launcher's side of Shizuku (optional, RF-81): whether it is installed, running and allowed, the request for the
 * permission, and the connection to [FileService]. Nothing here runs unless the user went looking for it: a missing
 * Shizuku is a state ([ShizukuState.NOT_INSTALLED]), not an error.
 */
class ShizukuClient(private val context: Context) {
    /** The connected service, or `null`. */
    @Volatile
    private var service: IFileService? = null

    /** Notifies a waiting call when the connection changes. */
    @Volatile
    private var connected = CountDownLatch(1)

    /** The connection to the service. */
    private val connection = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            service = IFileService.Stub.asInterface(binder)
            connected.countDown()
        }

        override fun onServiceDisconnected(name: ComponentName) {
            service = null
            connected = CountDownLatch(1)
        }
    }

    /** Whether the Shizuku app is installed (the manifest lists it in `queries`). */
    @Suppress("SwallowedException")
    private fun installed(): Boolean = try {
        context.packageManager.getPackageInfo(SHIZUKU_PACKAGE, 0)
        true
    } catch (e: PackageManager.NameNotFoundException) {
        false
    }

    /** The state of Shizuku now. */
    fun state(): ShizukuState {
        val running = runCatching { Shizuku.pingBinder() }.getOrDefault(false)
        val granted = running && runCatching { Shizuku.checkSelfPermission() == PackageManager.PERMISSION_GRANTED }.getOrDefault(false)
        return SavePaths.shizukuState(installed(), running, granted)
    }

    /** Asks Shizuku to show its permission dialog; [onResult] gets whether the user allowed the launcher. */
    fun requestPermission(onResult: (Boolean) -> Unit) {
        val listener = object : Shizuku.OnRequestPermissionResultListener {
            override fun onRequestPermissionResult(requestCode: Int, grantResult: Int) {
                Shizuku.removeRequestPermissionResultListener(this)
                if (requestCode == PERMISSION_REQUEST) onResult(grantResult == PackageManager.PERMISSION_GRANTED)
            }
        }
        Shizuku.addRequestPermissionResultListener(listener)
        runCatching { Shizuku.requestPermission(PERMISSION_REQUEST) }.onFailure {
            Shizuku.removeRequestPermissionResultListener(listener)
            onResult(false)
        }
    }

    /** The file service, started if needed; `null` when Shizuku is not ready or the service did not start in time. */
    fun files(): IFileService? {
        if (service == null && state() == ShizukuState.READY) bind()
        return service
    }

    /** Asks Shizuku to start the file service and waits for the connection, up to [BIND_TIMEOUT_MS]. */
    private fun bind() {
        val args = Shizuku.UserServiceArgs(ComponentName(context.packageName, FileService::class.java.name))
            .processNameSuffix("saves")
            .daemon(false)
            .version(SERVICE_VERSION)
        val latch = connected
        val started = runCatching { Shizuku.bindUserService(args, connection) }.isSuccess
        if (started) latch.await(BIND_TIMEOUT_MS, TimeUnit.MILLISECONDS)
    }
}
