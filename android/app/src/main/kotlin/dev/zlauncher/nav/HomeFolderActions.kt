package dev.zlauncher.nav

import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.FolderKind
import dev.zlauncher.launch.toMessage
import kotlinx.coroutines.launch

/**
 * Takes the Smart Folder of [kind] off the Home, as its switch in Settings > Home folders does; the menu closes and
 * the Home reloads without it. Its games stay where they are.
 */
fun AppViewModel.hideHomeFolder(kind: FolderKind) {
    overlay = null
    viewModelScope.launch {
        try {
            zl.core.call { it.setHomeFolderShown(kind, false) }
            refresh()
        } catch (e: CoreException) {
            message = e.toMessage()
        }
    }
}
