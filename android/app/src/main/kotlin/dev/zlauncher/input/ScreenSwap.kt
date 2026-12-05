package dev.zlauncher.input

import android.hardware.display.DisplayManager
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.display.DisplayRoles
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import kotlinx.coroutines.launch

/**
 * X on the Home: the grid and the hero trade displays, as the "Reverse display roles" setting does (the core keeps
 * it, so the choice stays after a restart). `false` on a single screen, where there is nothing to swap.
 */
fun AppViewModel.swapScreens(): Boolean {
    val manager = getApplication<android.app.Application>().getSystemService(DisplayManager::class.java)
    val settings = theme.value?.settings
        ?.takeIf { DisplayRoles.isDual(it, DisplayRoles.candidates(manager, it.externalDisplayDocking)) }
        ?: return false
    play(SoundAction.SCREEN_SWAP)
    viewModelScope.launch {
        try {
            zl.core.call { it.setReverseDisplayRoles(!settings.reverseDisplayRoles) }
            reloadTheme()
        } catch (e: CoreException) {
            message = e.toMessage()
        }
    }
    return true
}
