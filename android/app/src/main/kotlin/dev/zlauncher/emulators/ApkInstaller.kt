package dev.zlauncher.emulators

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageInstaller
import android.net.Uri
import android.provider.Settings
import androidx.core.content.ContextCompat
import java.io.File
import kotlin.coroutines.resume
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext

/** How an installer session ended. */
enum class InstallResult {
    /** The package is installed or updated. */
    INSTALLED,

    /** The user closed the system's confirmation. */
    CANCELLED,

    /** The installed app is signed by someone else: it has to be uninstalled first (by the user). */
    SIGNATURE_MISMATCH,

    /** The system refused for another reason. */
    FAILED,
}

/**
 * Hands a downloaded APK to Android's `PackageInstaller`. The system shows its own confirmation, so the
 * user always decides; nothing is installed silently and nothing is ever uninstalled here.
 */
class ApkInstaller(private val context: Context) {
    /** Whether the user allowed this app to install packages (Settings, "Install unknown apps"). */
    fun canInstall(): Boolean = context.packageManager.canRequestPackageInstalls()

    /** The system screen where the user allows this app to install packages. */
    fun permissionIntent(): Intent =
        Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /** Installs [apk]; returns when the system has answered (the user confirmed, refused or it failed). */
    suspend fun install(apk: File): InstallResult = withContext(Dispatchers.IO) {
        val installer = context.packageManager.packageInstaller
        val id = installer.createSession(PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL))
        val action = "$ACTION_PREFIX$id"
        suspendCancellableCoroutine { cont ->
            val receiver = object : BroadcastReceiver() {
                override fun onReceive(c: Context, intent: Intent) {
                    val result = answer(intent) ?: return
                    context.unregisterReceiver(this)
                    if (cont.isActive) cont.resume(result)
                }
            }
            ContextCompat.registerReceiver(context, receiver, IntentFilter(action), ContextCompat.RECEIVER_NOT_EXPORTED)
            cont.invokeOnCancellation {
                runCatching { context.unregisterReceiver(receiver) }
                runCatching { installer.abandonSession(id) }
            }
            commit(installer, id, apk, action)
        }
    }

    /** Writes [apk] into the session [id] and commits it; the answer comes to the broadcast of [action]. */
    private fun commit(installer: PackageInstaller, id: Int, apk: File, action: String) {
        installer.openSession(id).use { session ->
            apk.inputStream().use { input ->
                session.openWrite(APK_NAME, 0, apk.length()).use { out ->
                    input.copyTo(out)
                    session.fsync(out)
                }
            }
            val intent = Intent(action).setPackage(context.packageName)
            // Mutable: the installer adds the status to it.
            val flags = PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            session.commit(PendingIntent.getBroadcast(context, id, intent, flags).intentSender)
        }
    }

    /** The result an installer broadcast carries, or null while the system still waits for the user. */
    private fun answer(intent: Intent): InstallResult? = when (intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -1)) {
        PackageInstaller.STATUS_PENDING_USER_ACTION -> {
            @Suppress("DEPRECATION")
            val confirm = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT)
            confirm?.let { context.startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
            null
        }
        PackageInstaller.STATUS_SUCCESS -> InstallResult.INSTALLED
        PackageInstaller.STATUS_FAILURE_ABORTED -> InstallResult.CANCELLED
        PackageInstaller.STATUS_FAILURE_INCOMPATIBLE -> InstallResult.SIGNATURE_MISMATCH
        else -> InstallResult.FAILED
    }

    private companion object {
        /** Prefix of the action of the broadcast that tells a session's result. */
        const val ACTION_PREFIX = "dev.zlauncher.INSTALL_RESULT."

        /** Name of the file inside the session. */
        const val APK_NAME = "emulator.apk"
    }
}
