package dev.zlauncher.ui.menus

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.RadioButtonUnchecked
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.GameRunner
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import kotlinx.coroutines.launch

/** How [gameId] starts now, read again after every change; `null` before the user chose. */
@Composable
private fun rememberRunner(app: AppViewModel, gameId: Long): GameRunner? =
    produceState<GameRunner?>(null, app.resumeTick, gameId) {
        value = try {
            app.zl.core.call { it.gameRunner(gameId) }
        } catch (_: CoreException) {
            null
        }
    }.value

/** The labels of the installed apps by package (empty until read): a native version is named as its app. */
@Composable
private fun rememberAppLabels(app: AppViewModel): Map<String, String> =
    produceState(emptyMap<String, String>(), app.resumeTick) {
        value = app.zl.apps.list().associate { it.packageName to it.label }
    }.value

/**
 * The ways to start a game that has native versions (recompilations or ports filed under its console): its emulator,
 * then each native version. A check marks the current one; picking one keeps it for the game and starts the game.
 * The same rows answer the question of the first launch.
 */
@Composable
internal fun runnerEntries(app: AppViewModel, game: GameEntry): List<MenuEntry> {
    val current = rememberRunner(app, game.id)
    val labels = rememberAppLabels(app)
    val mark = { on: Boolean -> if (on) Icons.Rounded.CheckCircle else Icons.Rounded.RadioButtonUnchecked }
    val emulator = MenuEntry(mark(current == GameRunner.Emulator), stringResource(R.string.menu_runner_emulator)) {
        startWith(app, game, GameRunner.Emulator)
    }
    val ports = game.ports.map { port ->
        val runner = GameRunner.Native(port.`package`)
        MenuEntry(mark(current == runner), stringResource(R.string.menu_runner_native, labels[port.`package`] ?: port.title)) {
            startWith(app, game, runner)
        }
    }
    return listOf(emulator) + ports
}

/** The "Start with…" row of a game that has native versions, opening their list with [open]; `null` for other games. */
@Composable
internal fun launchWithEntry(game: GameEntry, open: () -> Unit): MenuEntry? =
    MenuEntry(Icons.Rounded.SwapHoriz, stringResource(R.string.menu_launch_with), submenu = true, onSelect = open)
        .takeIf { game.ports.isNotEmpty() }

/** Keeps [runner] for [game], closes the menu and starts the game with it; a failure becomes the message line. */
private fun startWith(app: AppViewModel, game: GameEntry, runner: GameRunner) {
    app.viewModelScope.launch {
        try {
            app.zl.core.call { it.setGameRunner(game.id, runner) }
            app.overlay = null
            app.launchGame(game)
        } catch (e: CoreException) {
            app.message = e.toMessage()
        }
    }
}
