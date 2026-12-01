package dev.zlauncher.ui.info

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.LaunchScreen
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.menus.SCREEN_CHOICES
import dev.zlauncher.ui.pad.PadButton
import kotlinx.coroutines.launch

/** The choice after [current] in the cycle automatic, hero display, grid display. */
internal fun nextScreen(current: LaunchScreen?): LaunchScreen? =
    SCREEN_CHOICES[(SCREEN_CHOICES.indexOf(current) + 1) % SCREEN_CHOICES.size]

/**
 * The screen this game starts on (RF-30), on the Info tab when a second display is on: A steps through automatic (its
 * console's choice or the setting), the hero display and the grid display.
 */
@Composable
internal fun ScreenButton(app: AppViewModel, game: GameEntry, modifier: Modifier) {
    val scope = rememberCoroutineScope()
    val stored by produceState<LaunchScreen?>(null, game.id) {
        value = try {
            app.zl.core.call { it.launchScreenChoice(game.id) }.game
        } catch (_: CoreException) {
            null
        }
    }
    // The stored choice once read, then what A picks here.
    var current by remember(game.id, stored) { mutableStateOf(stored) }
    val name = when (current) {
        null -> stringResource(R.string.menu_screen_auto_game)
        LaunchScreen.HERO -> stringResource(R.string.st_launch_hero)
        LaunchScreen.GRID -> stringResource(R.string.st_launch_grid)
    }
    PadButton(stringResource(R.string.info_screen, name), {
        val next = nextScreen(current)
        current = next
        scope.launch {
            try {
                app.zl.core.call { it.setGameLaunchScreen(game.id, next) }
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }, modifier)
}
