package dev.zlauncher.ui.home

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

/** Width reserved at the right of a paged grid for the page arrows. */
private val INDICATOR_WIDTH = 26.dp

/** Rows that fit a viewport of [viewportPx] when a row is [rowPx] tall; `0` while the row height is not known yet. */
fun rowsPerPage(viewportPx: Int, rowPx: Int): Int = if (rowPx <= 0 || viewportPx <= 0) 0 else maxOf(1, viewportPx / rowPx)

/** Pages needed for [items] focusable cells in [columns] columns and [rows] rows per page (at least one). */
fun pageCount(items: Int, columns: Int, rows: Int): Int {
    val perPage = maxOf(1, columns * rows)
    return maxOf(1, (items + perPage - 1) / perPage)
}

/** The page that holds the cell at [index]. */
fun pageOf(index: Int, columns: Int, rows: Int): Int = maxOf(0, index) / maxOf(1, columns * rows)

/** Index of the first cell of [page]. */
fun pageStart(page: Int, columns: Int, rows: Int): Int = page * columns * rows

/** Spacer cells to add after [cells] cells so the last page is as tall as the others (never negative). */
fun fillerCount(cells: Int, items: Int, columns: Int, rows: Int): Int =
    maxOf(0, pageCount(items, columns, rows) * columns * rows - cells)

/**
 * The cell to focus when a vertical move from [index] leaves the page: [down] is the direction.
 * `null` when the move stays inside the page (the normal focus search handles it) or there is nowhere to go.
 */
fun pageStep(index: Int, items: Int, columns: Int, rows: Int, down: Boolean): Int? {
    val row = index / columns
    val inPage = row % rows
    return when {
        down && inPage == rows - 1 && (row + 1) * columns < items -> minOf(index + columns, items - 1)
        !down && inPage == 0 && row > 0 -> index - columns
        else -> null
    }
}

/**
 * Paging state of a grid: [keys] are the focusable cells in grid order (they come first in the grid), the
 * rows per page are what fits the viewport, and the focus decides the page.
 */
@Stable
class GridPager(
    /** The grid being paged. */
    val grid: LazyGridState,
    private val memory: FocusMemory,
    /** Focus keys of the focusable cells, in grid order. */
    val keys: List<String>,
    /** Columns of the grid. */
    val columns: Int,
) {
    /** Rows that fit a page; `0` until the first layout. */
    val rows: Int by derivedStateOf {
        val info = grid.layoutInfo
        val rowPx = info.visibleItemsInfo.firstOrNull()?.size?.height ?: 0
        rowsPerPage(info.viewportSize.height - info.beforeContentPadding - info.afterContentPadding, rowPx)
    }

    /** Number of pages. */
    val pages: Int get() = pageCount(keys.size, columns, maxOf(1, rows))

    /** The page on screen now. */
    val page: Int by derivedStateOf {
        val perPage = columns * maxOf(1, rows)
        ((grid.firstVisibleItemIndex + perPage / 2) / perPage).coerceIn(0, pages - 1)
    }

    /** Index in [keys] of the cell focused last, `-1` when none of them. */
    fun focusedIndex(): Int = keys.indexOf(memory.lastKey)

    /** Scrolls to the page of [index] and focuses that cell, so the focus is never left on a cell scrolled away. */
    suspend fun goTo(index: Int) {
        val target = index.coerceIn(0, keys.lastIndex)
        grid.animateScrollToItem(pageStart(pageOf(target, columns, maxOf(1, rows)), columns, maxOf(1, rows)))
        memory.requesterOf(keys[target]).requestSoon()
    }

    /** Turns to [target] page (clamped), focusing its first cell. */
    suspend fun goToPage(target: Int) {
        goTo(pageStart(target.coerceIn(0, pages - 1), columns, maxOf(1, rows)))
    }

    /** Handles a D-pad press that would leave the page: `true` when it turned the page. */
    fun turn(key: Key, scope: CoroutineScope): Boolean {
        val down = key == Key.DirectionDown
        val current = focusedIndex()
        val vertical = down || key == Key.DirectionUp
        val target = if (vertical && rows > 0 && current >= 0) pageStep(current, keys.size, columns, rows, down) else null
        target?.let { scope.launch { goTo(it) } }
        return target != null
    }
}

/** The pager of [grid] when discrete paging is on in the settings, `null` otherwise (the grid scrolls freely). */
@Composable
fun rememberGridPager(grid: LazyGridState, memory: FocusMemory, keys: List<String>, columns: Int): GridPager? {
    val on = LocalZTheme.current.settings.discretePaging
    val pager = remember(grid, memory, keys, columns) { GridPager(grid, memory, keys, columns) }
    val focused = pager.focusedIndex()
    val rows = pager.rows
    LaunchedEffect(on, focused, rows) {
        if (on && focused >= 0 && rows > 0) {
            grid.animateScrollToItem(pageStart(pageOf(focused, columns, rows), columns, rows))
        }
    }
    return pager.takeIf { on }
}

/** Space the grid leaves at its right: room for the page arrows when paged, [normal] otherwise. */
fun GridPager?.endGap(normal: Dp): Dp = if (this == null) normal else INDICATOR_WIDTH

/** Adds the filler cells that make the last page as tall as the others; [cells] is what the grid holds already. */
fun LazyGridScope.pageFiller(pager: GridPager?, cells: Int) {
    if (pager == null || pager.rows == 0) return
    val count = fillerCount(cells, pager.keys.size, pager.columns, pager.rows)
    items(count) { Spacer(Modifier.fillMaxWidth().aspectRatio(1f)) }
}

/** Wraps a grid: turns the page on D-pad presses past its edge and draws the page arrows over its right side. */
@Composable
fun PagingFrame(pager: GridPager?, modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val scope = rememberCoroutineScope()
    val keyed = if (pager == null) modifier else modifier.onPreviewKeyEvent {
        it.type == KeyEventType.KeyDown && pager.turn(it.key, scope)
    }
    Box(keyed.fillMaxSize()) {
        content()
        if (pager != null && pager.pages > 1) PageArrows(pager, scope, Modifier.align(Alignment.CenterEnd))
    }
}

/** Up and down arrows with the page number between them; a tap turns the page. */
@Composable
private fun PageArrows(pager: GridPager, scope: CoroutineScope, modifier: Modifier) {
    val theme = LocalZTheme.current
    val page = pager.page
    Column(modifier.padding(end = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        PageArrow(Icons.Rounded.KeyboardArrowUp, page > 0) { scope.launch { pager.goToPage(page - 1) } }
        Text("${page + 1}/${pager.pages}", color = theme.textPrimary.copy(alpha = 0.6f), fontSize = 11.sp)
        PageArrow(Icons.Rounded.KeyboardArrowDown, page < pager.pages - 1) { scope.launch { pager.goToPage(page + 1) } }
    }
}

/** One arrow: dimmed when there is no page that way; it does not take the focus, the D-pad turns pages itself. */
@Composable
private fun PageArrow(icon: ImageVector, enabled: Boolean, onTap: () -> Unit) {
    val theme = LocalZTheme.current
    val alpha = if (enabled) 0.7f else 0.2f
    Box(
        Modifier.size(INDICATOR_WIDTH).pointerInput(enabled) { detectTapGestures { if (enabled) onTap() } },
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, null, Modifier.size(22.dp), tint = theme.textPrimary.copy(alpha = alpha))
    }
}
