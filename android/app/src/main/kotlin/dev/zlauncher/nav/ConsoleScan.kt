package dev.zlauncher.nav

import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.NewArt
import dev.zlauncher.core.RomHashing
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.launch.toMessage
import kotlinx.coroutines.launch

/** A scan whose events nobody follows. */
private object UnwatchedScan : ScanListener {
    override fun onEvent(event: ScanEvent) = Unit
}

/** Y menu > Rescan this console: closes the menu, scans [folderId] and shows what was found. */
fun AppViewModel.rescanConsoleFromMenu(folderId: String) {
    overlay = null
    viewModelScope.launch {
        message = try {
            scanConsole(folderId)
        } catch (e: CoreException) {
            e.toMessage()
        }
    }
}

/**
 * Scans the folders of console [folderId] alone (a platform or a group folder such as PC), then does what follows
 * any scan: the open screens read the library again, art is fetched for the new games and their checksums are
 * computed. Returns what was found, as the message the user reads.
 */
suspend fun AppViewModel.scanConsole(folderId: String): UiMessage {
    val since = NewArt.now()
    val summary = zl.core.call { it.scanFolder(folderId, UnwatchedScan) }
    resumeTick++
    NewArt.afterScan(zl, since, summary.added) { resumeTick++ }
    RomHashing.afterScan(zl)
    return UiMessage(R.string.st_scan_result, listOf(summary.added.toString(), summary.updated.toString(), summary.missing.toString()))
}
