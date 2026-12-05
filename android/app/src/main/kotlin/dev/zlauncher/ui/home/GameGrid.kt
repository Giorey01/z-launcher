package dev.zlauncher.ui.home

import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import androidx.compose.runtime.produceState
import androidx.compose.runtime.getValue
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.HeroTarget
import dev.zlauncher.nav.Screen
import dev.zlauncher.pcgames.isAddPcGameTile
import dev.zlauncher.pods.LeadTileSlotItem
import dev.zlauncher.ui.pad.FocusMemory

/** Rows the grid fills with empty slots when there are fewer games. */
private const val MIN_ROWS = 3

/** A cell of the game grid. */
private sealed interface Cell {
    /** A Pod lead tile (§7). */
    data class Lead(val item: LeadTileSlotItem) : Cell

    /** A game. */
    data class Game(val game: GameEntry) : Cell

    /** An empty slot at [index]. */
    data class Empty(val index: Int) : Cell
}

/** The lead items and games followed by empty slots that complete the last row of [columns] and fill [MIN_ROWS] rows. */
private fun cellsOf(leads: List<LeadTileSlotItem>, games: List<GameEntry>, columns: Int): List<Cell> {
    val items = leads.map { Cell.Lead(it) } + games.map { Cell.Game(it) }
    val rows = maxOf(MIN_ROWS, (items.size + columns - 1) / columns)
    val total = rows * columns
    return items + (items.size until total).map { Cell.Empty(it) }
}

/**
 * The covers of [games] preceded by optional [leads] (Pod lead tiles), in square columns
 * with faint empty slots after the last one. The columns are the grid spec's (the zoom level, RF-23).
 */
@Composable
fun GameGrid(
    app: AppViewModel,
    games: List<GameEntry>,
    state: LazyGridState,
    memory: FocusMemory,
    leads: List<LeadTileSlotItem> = emptyList(),
) {
    val spec = LocalGridSpec.current
    val columns = spec.gameColumns
    app.organize.columns = columns
    val allCells = cellsOf(leads, games, columns)
    if (spec.rows == 1) {
        val nonEmpties = leads.map { Cell.Lead(it) } + games.map { Cell.Game(it) }
        OneRow(nonEmpties, spec) { cell, _ -> RenderCell(app, cell, memory) }
        return
    }
    val keys = remember(leads, games) { leads.map { leadKey(it) } + games.map { gameKey(it.id) } }
    val pager = rememberGridPager(state, memory, keys, columns)
    PagingFrame(pager, jumper = rememberGridJumper(state, memory, keys, columns)) {
        LazyVerticalGrid(
            GridCells.Fixed(columns),
            Modifier.fillMaxSize().padding(start = 5.dp, end = pager.endGap(5.dp)),
            state,
            contentPadding = androidx.compose.foundation.layout.PaddingValues(top = 6.dp),
            horizontalArrangement = Arrangement.Start,
            userScrollEnabled = pager == null,
        ) {
            items(allCells, key = {
                when (it) {
                    is Cell.Lead -> leadKey(it.item)
                    is Cell.Game -> it.game.id
                    is Cell.Empty -> -1L - it.index
                }
            }) { cell ->
                RenderCell(app, cell, memory)
            }
            pageFiller(pager, allCells.size)
        }
    }
}

/** Focus key of a Pod lead tile. */
private fun leadKey(item: LeadTileSlotItem): String = "lead:${item.podId}:${item.label}"

/** Draws one cell inside the grid. */
@Composable
private fun RenderCell(app: AppViewModel, cell: Cell, memory: FocusMemory) {
    when (cell) {
        is Cell.Lead -> LeadTile(
            cell.item,
            { if (isAddPcGameTile(cell.item)) app.pcAdd.start() else app.open(Screen.Pod(cell.item.podId, cell.item.route)) },
            Modifier.then(memory.track(leadKey(cell.item))),
        )
        is Cell.Game -> GameTile(
            cell.game,
            rememberTileBadge(app, cell.game),
            { app.organize.activate(cell.game) },
            { app.organize.menu { openGameMenu(app, cell.game) } },
            Modifier.then(memory.track(gameKey(cell.game.id))),
            onFocused = { app.hero = HeroTarget.Game(cell.game) },
            mark = app.organize.markOf(cell.game.id),
        )
        is Cell.Empty -> EmptySlot()
    }
}

/** The badge of [game]'s tile from the Pods, `null` until read or when they have none. */
@Composable
private fun rememberTileBadge(app: AppViewModel, game: GameEntry): String? {
    val badge by produceState<String?>(null, game.id, app.resumeTick) {
        value = withContext(Dispatchers.Default) { app.tileBadges.of(game, app.resumeTick) }
    }
    return badge
}

/** An invisible spacer of the given height, for headers that sit between the dock and a grid. */
@Composable
fun GridTopSpace() {
    Box(Modifier.padding(top = 4.dp))
}
