package dev.zlauncher.ui.info

import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import dev.zlauncher.nav.AppViewModel

/**
 * Plays the jingle of a game (its own, else its console's) once when its page opens (RF-52), and cuts it when the page
 * closes. Nothing plays for a game without one, or with the jingle volume at zero.
 */
@Composable
internal fun JingleOnOpen(app: AppViewModel, gameId: Long) {
    LaunchedEffect(gameId) {
        val found = runCatching { app.zl.core.call { it.jingleForGame(gameId) } }.getOrNull()
        val volume = app.theme.value?.settings?.jingleVolume ?: 0f
        if (found != null) app.zl.jingle.play(found.path, volume)
    }
    DisposableEffect(gameId) { onDispose { app.zl.jingle.stop() } }
}
