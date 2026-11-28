package dev.zlauncher.emulators

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.nativecore.ApkDownloadException
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.EmulatorUpdate
import dev.zlauncher.core.nativecore.TransferListener
import dev.zlauncher.core.nativecore.UpdateMode
import dev.zlauncher.core.nativecore.UpdateState
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import java.io.File
import kotlinx.coroutines.launch

/** What the dialog of an emulator says after an action. */
sealed interface UpdateNotice {
    /** The user has to allow this app to install packages; the system screen is opened. */
    data object NeedsPermission : UpdateNotice

    /** The emulator was installed or updated. */
    data object Installed : UpdateNotice

    /** The user closed the system's confirmation. */
    data object InstallCancelled : UpdateNotice

    /** The installed app has another signature: the user has to uninstall it first (never done here). */
    data object SignatureMismatch : UpdateNotice

    /** The system refused to install the APK. */
    data object InstallFailed : UpdateNotice

    /** The download failed, with the exception that tells why. */
    data class DownloadFailed(
        /** What the core reported. */
        val error: ApkDownloadException,
    ) : UpdateNotice
}

/** The bytes of the APK received and its size when the server says. */
data class UpdateTransfer(
    /** Emulator being downloaded. */
    val emulatorId: String,
    /** Bytes received. */
    val done: Long,
    /** Size of the file, `null` when not known. */
    val total: Long?,
)

/**
 * The state of the emulator manager (RF-12): the list of emulators with their versions, the daily-check
 * setting, the open dialog and the download in progress. The logic (sources, versions, checksum) is in the
 * core; this keeps what the screens show and hands the APK to Android's installer.
 */
class EmulatorUpdates(private val app: AppViewModel) {
    /** The emulators with a release source, updates first. */
    var items by mutableStateOf<List<EmulatorUpdate>>(emptyList())
        private set

    /** Whether the app checks once a day by itself. */
    var autoCheck by mutableStateOf(false)
        private set

    /** A check on the network is running. */
    var checking by mutableStateOf(false)
        private set

    /** Id of the emulator whose dialog is open, `null` when none. */
    var dialog by mutableStateOf<String?>(null)
        private set

    /** The download in progress, `null` when none. */
    var transfer by mutableStateOf<UpdateTransfer?>(null)
        private set

    /** The install is waiting for the user at the system's confirmation. */
    var installing by mutableStateOf(false)
        private set

    /** What the dialog says after the last action. */
    var notice by mutableStateOf<UpdateNotice?>(null)
        private set

    /** Set when the user asked to stop the download. */
    private var stop = false

    /** The installer of the app. */
    private val installer = ApkInstaller(app.zl)

    /** How many emulators have a newer release (the badge). */
    val available: Int get() = items.count { it.state == UpdateState.UPDATE_AVAILABLE }

    /** The emulator of the open dialog. */
    val selected: EmulatorUpdate? get() = items.firstOrNull { it.emulatorId == dialog }

    /** Reads the list from the saved answers: no network, so the page opens at once. */
    fun load() {
        app.viewModelScope.launch { refresh(UpdateMode.CACHED) }
    }

    /** Asks the sources again (a conditional request each: an unchanged release costs nothing). */
    fun checkNow() {
        if (checking) return
        app.viewModelScope.launch {
            checking = true
            refresh(UpdateMode.FORCE)
            checking = false
        }
    }

    /** At start: when the user turned the daily check on, a day passed and the device is on Wi-Fi, checks. */
    fun checkIfDue() {
        app.viewModelScope.launch {
            val due = try {
                app.zl.core.call { it.emulatorUpdatesDue() }
            } catch (_: CoreException) {
                false
            }
            if (due && DevicePackages.onUnmeteredWifi(app.zl)) refresh(UpdateMode.DUE)
        }
    }

    /** Turns the daily check on or off. */
    fun turnAutoCheck(on: Boolean) {
        app.viewModelScope.launch {
            try {
                app.zl.core.call { it.setEmulatorAutoCheck(on) }
                autoCheck = on
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** Reads the list in [mode]. */
    private suspend fun refresh(mode: UpdateMode) {
        try {
            val installed = DevicePackages.read(app.zl)
            items = app.zl.core.call { it.emulatorUpdates(installed, mode) }
            autoCheck = app.zl.core.call { it.emulatorAutoCheck() }
        } catch (e: CoreException) {
            app.message = e.toMessage()
        }
    }

    /** Opens the dialog of an emulator. */
    fun open(id: String) {
        notice = null
        dialog = id
    }

    /** Closes the dialog (B); a download in progress is stopped and resumes next time. Returns whether one was open. */
    fun close(): Boolean {
        stop = true
        val was = dialog != null
        dialog = null
        notice = null
        return was
    }

    /** Downloads the latest APK of [item], checks it and hands it to the installer. */
    fun install(item: EmulatorUpdate) {
        if (transfer != null || installing) return
        if (!installer.canInstall()) {
            notice = UpdateNotice.NeedsPermission
            app.zl.startActivity(installer.permissionIntent())
            return
        }
        app.viewModelScope.launch {
            stop = false
            notice = null
            val result = download(item)
            notice = result?.let { run(it) }
            if (notice == UpdateNotice.Installed) refresh(UpdateMode.CACHED)
        }
    }

    /** Downloads the APK; the file, or `null` after setting [notice] to the failure. */
    private suspend fun download(item: EmulatorUpdate): File? {
        transfer = UpdateTransfer(item.emulatorId, 0, item.latest?.size?.toLong())
        val listener = object : TransferListener {
            override fun onProgress(done: ULong, total: ULong?) {
                transfer = UpdateTransfer(item.emulatorId, done.toLong(), total?.toLong())
            }

            override fun isCancelled(): Boolean = stop
        }
        return try {
            File(app.zl.core.call { it.downloadEmulatorApk(item.emulatorId, app.zl.cacheDir.path, listener) })
        } catch (_: ApkDownloadException.Cancelled) {
            null
        } catch (e: ApkDownloadException) {
            notice = UpdateNotice.DownloadFailed(e)
            null
        } finally {
            transfer = null
        }
    }

    /** Runs the system installer on [apk]; what to tell the user. */
    private suspend fun run(apk: File): UpdateNotice {
        installing = true
        return try {
            when (installer.install(apk)) {
                InstallResult.INSTALLED -> UpdateNotice.Installed
                InstallResult.CANCELLED -> UpdateNotice.InstallCancelled
                InstallResult.SIGNATURE_MISMATCH -> UpdateNotice.SignatureMismatch
                InstallResult.FAILED -> UpdateNotice.InstallFailed
            }
        } finally {
            installing = false
        }
    }
}
