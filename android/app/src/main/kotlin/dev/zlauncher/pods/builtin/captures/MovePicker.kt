package dev.zlauncher.pods.builtin.captures

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme

/** The games a capture can move to: every game but [current], by title, ignoring case. */
internal fun moveTargets(games: List<GameEntry>, current: Long?): List<GameEntry> =
    games.filter { it.id != current }.sortedBy { it.displayTitle.lowercase() }

/**
 * The game a capture goes to (RF-66): "Without a game" first, then every other game by title. A picks; B goes back. The
 * choice is the user's: later scans keep the capture there.
 */
@Composable
internal fun MovePicker(core: CoreProvider, current: Long?, onPick: (Long?) -> Unit, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    val games by produceState(emptyList<GameEntry>(), current) {
        value = runCatching { core.call { it.games(null) } }.getOrDefault(emptyList())
    }
    val theme = LocalZTheme.current
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.cap_move_title), color = theme.textPrimary, fontSize = 17.sp)
        LazyColumn(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            if (current != null) {
                item(key = "none") { Row(stringResource(R.string.cap_no_game)) { onPick(null) } }
            }
            items(moveTargets(games, current), key = { it.id }) { game ->
                Row(game.displayTitle + "  ·  " + game.platformName) { onPick(game.id) }
            }
        }
    }
}

/** One choice of the list. */
@Composable
private fun Row(text: String, onClick: () -> Unit) {
    PadTile(onClick, Modifier.fillMaxWidth()) {
        Text(text, Modifier.padding(14.dp), color = LocalZTheme.current.textPrimary, fontSize = 15.sp, maxLines = 1)
    }
}
