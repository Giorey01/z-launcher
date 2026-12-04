package dev.zlauncher.pods.builtin.saves

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SaveCard
import dev.zlauncher.ui.art.ArtImage
import dev.zlauncher.ui.input.GamepadKeyboard
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.TileSurface
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.theme.LocalZTheme

/** Narrowest a card gets: three fit across the second display of a dual-screen handheld. */
private val CARD_MIN = 150.dp

/** Height of the picture of a card. */
private val ART_HEIGHT = 84.dp

/** Shape of a card. */
private val CARD_SHAPE = RoundedCornerShape(12.dp)

/** Focus key of the card of the game [id]. */
private fun cardKey(id: Long) = "saves:$id"

/** The cards the query leaves, in the order of the matches; all of them without a query. */
internal fun shownCards(cards: List<SaveCard>, matches: List<Long>?): List<SaveCard> {
    if (matches == null) return cards
    val byId = cards.associateBy { it.game.id }
    return matches.mapNotNull(byId::get)
}

/** The games that have saves: search bar, the emulators that need access, and a card for each game. */
@Composable
internal fun SavesGrid(state: SavesState, memory: FocusMemory, close: () -> Unit) {
    val grid = rememberLazyGridState()
    val cards = shownCards(state.library?.games.orEmpty(), state.matches)
    LaunchedEffect(state.query) { state.search() }
    // The card left last if it is still there, else the first one: also after the keyboard or a dialog closes.
    LaunchedEffect(state.library != null, state.keyboard, state.dialog == null) {
        if (state.keyboard || state.dialog != null || memory.restoreSoon()) return@LaunchedEffect
        cards.firstOrNull()?.let { memory.requesterOf(cardKey(it.game.id)).requestSoon() }
    }
    val intoGrid = Modifier.focusProperties {
        down = memory.entryOf(grid.layoutInfo.visibleItemsInfo.mapNotNull { cards.getOrNull(it.index)?.let { c -> cardKey(c.game.id) } })
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        GridHeader(state, intoGrid, close)
        AccessBanner(state, intoGrid)
        if (state.keyboard) {
            GamepadKeyboard(state.query, { state.query = it }, { state.keyboard = false }, { state.keyboard = false })
        } else {
            Cards(state, cards, memory, grid)
        }
    }
}

/** The search bar, the settings and the way out. */
@Composable
private fun GridHeader(state: SavesState, modifier: Modifier, close: () -> Unit) {
    val theme = LocalZTheme.current
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(R.string.saves_title), color = theme.textPrimary, fontSize = 19.sp, fontWeight = FontWeight.Bold, maxLines = 1)
        PadTile({ state.keyboard = !state.keyboard }, modifier.weight(1f).height(44.dp)) {
            Text(
                state.query.ifEmpty { stringResource(R.string.saves_search_hint) },
                Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 11.dp),
                color = if (state.query.isEmpty()) theme.textSecondary else theme.textPrimary,
                fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
        }
        IconTile(Icons.Rounded.Settings, stringResource(R.string.saves_settings), { state.dialog = SavesDialog.Settings }, modifier)
        IconTile(Icons.Rounded.Close, stringResource(R.string.saves_close), close, modifier)
    }
}

/** One line when some emulator needs a permission or Shizuku; it opens the settings, which say which. */
@Composable
private fun AccessBanner(state: SavesState, modifier: Modifier) {
    val blocked = state.library?.emulators.orEmpty().count { it.reach in UNREACHABLE_CODES && it.reach != "FOLDER_NOT_FOUND" }
    if (blocked == 0 || state.keyboard) return
    NoticeLine(stringResource(R.string.saves_access_banner, blocked), { state.dialog = SavesDialog.Settings }, modifier.fillMaxWidth())
}

/** The grid of the cards, or what to say when there is none. */
@Composable
private fun Cards(state: SavesState, cards: List<SaveCard>, memory: FocusMemory, grid: LazyGridState) {
    if (cards.isEmpty()) {
        if (state.library == null) return
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            val text = if (state.matches == null) R.string.saves_grid_empty else R.string.saves_grid_no_match
            Text(stringResource(text), color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
        }
        return
    }
    LazyVerticalGrid(
        GridCells.Adaptive(CARD_MIN), Modifier.fillMaxSize(), grid,
        horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        items(cards, key = { it.game.id }) { card -> GameCard(card, { state.open(card.game) }, memory) }
    }
}

/** A game: its picture, title and what the vault knows of its saves. */
@Composable
private fun GameCard(card: SaveCard, onClick: () -> Unit, memory: FocusMemory) {
    val theme = LocalZTheme.current
    PadTile(onClick, Modifier.fillMaxWidth().then(memory.track(cardKey(card.game.id))), surface = TileSurface.CARD, shape = CARD_SHAPE) {
        Column(Modifier.fillMaxWidth().padding(8.dp)) {
            val picture = Modifier.fillMaxWidth().height(ART_HEIGHT).clip(RoundedCornerShape(8.dp))
            val art = card.game.icon ?: card.game.hero
            if (art != null) {
                ArtImage(art, picture, ContentScale.Crop)
            } else {
                Box(picture, contentAlignment = Alignment.Center) { Icon(Icons.Rounded.Save, null, tint = theme.textSecondary) }
            }
            Text(
                card.game.displayTitle, color = theme.textPrimary, fontSize = 13.sp, fontWeight = FontWeight.SemiBold,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            Text(cardStatus(card), color = theme.textSecondary, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** The line under a card's title. */
@Composable
private fun cardStatus(card: SaveCard): String {
    val main = when {
        card.versions > 0u -> stringResource(R.string.saves_card_versions, card.versions.toInt())
        card.blocked == "FOLDER_NOT_FOUND" && !card.own && !card.shared -> stringResource(R.string.saves_card_folder)
        card.blocked != null && !card.own && !card.shared -> stringResource(R.string.saves_card_locked)
        else -> stringResource(R.string.saves_card_none)
    }
    return if (card.shared) main + " · " + stringResource(R.string.saves_card_shared) else main
}
