package dev.zlauncher.pods.builtin.saves

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.pods.PodHost
import dev.zlauncher.ui.pad.FocusMemory

/** Makes B close what [state] has open (dialog, keyboard, game) before the screen is left. */
@Composable
private fun CloseInsideOnBack(state: SavesState) {
    DisposableEffect(state) {
        SavesBack.handler = state::back
        onDispose { SavesBack.handler = null }
    }
}

/** The Saves tab of a game's sheet (RF-33): the versions of the game and the actions. */
@Composable
fun SavesTab(host: PodHost, game: GameEntry) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val state = remember(game.id) { SavesState(context, scope, game.id) { host.toast(it) } }
    LaunchedEffect(game.id) { state.load() }
    CloseInsideOnBack(state)
    Box(Modifier.fillMaxSize()) {
        SaveDetail(state, header = null)
        SavesDialogs(state)
    }
}

/** The screen of the Pod (RF-60): the games with saves, searchable, and the versions of the one opened. */
@Composable
fun SavesVault(host: PodHost) {
    val theme = host.theme
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val state = remember { SavesState(context, scope, null) { host.toast(it) } }
    val memory = remember { FocusMemory() }
    LaunchedEffect(Unit) { state.load() }
    CloseInsideOnBack(state)
    Box(Modifier.fillMaxSize().background(theme.backgroundBrush()).padding(16.dp)) {
        if (state.selected == null) {
            SavesGrid(state, memory) { host.close() }
        } else {
            SaveDetail(state, state.shown?.let { SavesTitle(it.displayTitle, it.platformName) })
        }
        SavesDialogs(state)
    }
}

/** The saves of the game [id], opened from its menu: the versions to go back to, and the other actions. */
@Composable
internal fun SavesOfGame(host: PodHost, id: Long, header: SavesTitle) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val state = remember(id) { SavesState(context, scope, id) { host.toast(it) } }
    LaunchedEffect(id) { state.load() }
    CloseInsideOnBack(state)
    Box(Modifier.fillMaxSize().background(host.theme.backgroundBrush()).padding(16.dp)) {
        SaveDetail(state, header) { host.close() }
        SavesDialogs(state)
    }
}
