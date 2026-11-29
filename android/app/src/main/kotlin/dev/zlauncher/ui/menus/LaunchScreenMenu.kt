package dev.zlauncher.ui.menus

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.LaunchScreen
import dev.zlauncher.core.nativecore.LaunchScreenChoice
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import kotlinx.coroutines.launch

/** The three choices of a level, in menu order: automatic (the next level decides), the hero display, the grid display. */
internal val SCREEN_CHOICES: List<LaunchScreen?> = listOf(null, LaunchScreen.HERO, LaunchScreen.GRID)

/** The choices of [gameId] and of its console, read again after every change. */
@Composable
private fun rememberScreenChoice(app: AppViewModel, gameId: Long): LaunchScreenChoice? =
    produceState<LaunchScreenChoice?>(null, app.resumeTick, gameId) {
        value = try {
            app.zl.core.call { it.launchScreenChoice(gameId) }
        } catch (_: CoreException) {
            null
        }
    }.value

/** The label of [screen] at one level: "automatic" names what decides instead. */
@Composable
private fun screenLabel(screen: LaunchScreen?, forGame: Boolean): String = when (screen) {
    null -> stringResource(if (forGame) R.string.menu_screen_auto_game else R.string.menu_screen_auto_console)
    LaunchScreen.HERO -> stringResource(R.string.st_launch_hero)
    LaunchScreen.GRID -> stringResource(R.string.st_launch_grid)
}

/** Stores one choice, then reads the lists again; a failure becomes the message line. */
private fun store(app: AppViewModel, block: (dev.zlauncher.core.nativecore.Core) -> Unit) {
    app.viewModelScope.launch {
        try {
            app.zl.core.call(block)
            app.refresh()
        } catch (e: CoreException) {
            app.message = e.toMessage()
        }
    }
}

/**
 * The display a game starts on in the dual-screen mode (RF-30, RF-62): three rows for the game, then three for its
 * console. The game's choice wins over the console's, and "automatic" on both leaves it to the setting. A check marks
 * the current choice of each level.
 */
@Composable
internal fun launchScreenEntries(app: AppViewModel, game: GameEntry): List<MenuEntry> {
    val choice = rememberScreenChoice(app, game.id) ?: return emptyList()
    val forGame = SCREEN_CHOICES.map { screen ->
        val label = stringResource(R.string.menu_screen_this_game, screenLabel(screen, forGame = true))
        MenuEntry(if (choice.game == screen) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked, label) {
            store(app) { it.setGameLaunchScreen(game.id, screen) }
        }
    }
    val forConsole = SCREEN_CHOICES.map { screen ->
        val label = stringResource(R.string.menu_screen_this_console, game.platformName, screenLabel(screen, forGame = false))
        MenuEntry(if (choice.platform == screen) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked, label) {
            store(app) { it.setPlatformLaunchScreen(game.platformId, screen) }
        }
    }
    return forGame + forConsole
}
