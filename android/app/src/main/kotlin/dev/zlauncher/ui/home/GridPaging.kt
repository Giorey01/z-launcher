package dev.zlauncher.ui.home

import dev.zlauncher.ui.pad.motionMs
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.gestures.BringIntoViewSpec
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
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
import androidx.compose.runtime.CompositionLocalProvider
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
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

/**
 * How long a page turn takes. Short on purpose: the cursor travels with the page, so a long animation only
 * makes the move feel slow on a handheld.
 */
private const val PAGE_TURN_MS = 180

/**
 * Scroll distance that puts a cell [size] px long, whose leading edge is [offset] px from the viewport's, in the
 * middle of a viewport [containerSize] px long. The grid clamps the scroll at its ends, so the first and last rows
 * stay where they are.
 */
fun centringDistance(offset: Float, size: Float, containerSize: Float): Float = offset - (containerSize - size) / 2f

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
 * Pixels to scroll to bring the row of [target] to the top, from a grid whose first visible cell is [firstIndex]
 * scrolled [firstOffset] px into its row; rows are [rowStride] px apart and have [columns] cells.
 */
fun pageScrollDistance(firstIndex: Int, firstOffset: Int, target: Int, columns: Int, rowStride: Int): Float =
    ((target / columns - firstIndex / columns) * rowStride - firstOffset).toFloat()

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
 * The cell L2 ([forward] false) or R2 ([forward] true) jumps to from [index]: one page of [columns] × [rows] cells
 * away in the same column, held to the first and last cell. `null` when there is nowhere to go.
 */
fun jumpTarget(index: Int, items: Int, columns: Int, rows: Int, forward: Boolean): Int? {
    val step = columns * rows
    if (index < 0 || items <= 0 || step <= 0) return null
    val target = (if (forward) index + step else index - step).coerceIn(0, items - 1)
    return target.takeIf { it != index }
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
    /** Duration of a page turn at the user's animation speed; `0` turns at once. */
    val turnMs: Int = PAGE_TURN_MS,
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

    /** Distance in px between two rows: measured on two visible rows (it includes any spacing), else the row height. */
    private fun rowStride(): Int {
        val items = grid.layoutInfo.visibleItemsInfo
        val first = items.firstOrNull()
        val next = first?.let { f -> items.firstOrNull { it.index / columns > f.index / columns } }
        return when {
            first == null -> 0
            next == null -> first.size.height
            else -> (next.offset.y - first.offset.y) / (next.index / columns - first.index / columns)
        }
    }

    /** Animates the grid so the first row of [page] is at the top, in [turnMs], then snaps the last pixels. */
    suspend fun scrollToPage(page: Int) {
        val start = pageStart(page, columns, maxOf(1, rows))
        val stride = rowStride()
        if (stride > 0) {
            val distance = pageScrollDistance(grid.firstVisibleItemIndex, grid.firstVisibleItemScrollOffset, start, columns, stride)
            grid.animateScrollBy(distance, tween(turnMs, easing = FastOutSlowInEasing))
        }
        if (grid.firstVisibleItemIndex != start || grid.firstVisibleItemScrollOffset != 0) grid.scrollToItem(start)
    }

    /**
     * Focuses the cell at [index] right away and scrolls to its page at the same time, so the cursor travels
     * with the page instead of arriving after it. The cell is not composed until the scroll shows its row:
     * [requestSoon] retries over the next frames.
     */
    suspend fun goTo(index: Int) {
        val target = index.coerceIn(0, keys.lastIndex)
        coroutineScope {
            launch { memory.requesterOf(keys[target]).requestSoon() }
            scrollToPage(pageOf(target, columns, maxOf(1, rows)))
        }
    }

    /** Turns to [target] page (clamped), focusing its first cell. */
    suspend fun goToPage(target: Int) {
        goTo(pageStart(target.coerceIn(0, pages - 1), columns, maxOf(1, rows)))
    }

    /**
     * Ends a drag that started on [from]: past [threshold] pixels ([dragged] is positive when the finger went up)
     * the next or previous page, focusing its first cell; otherwise the grid goes back to [from].
     */
    suspend fun settle(from: Int, dragged: Float, threshold: Float) {
        val by = when {
            dragged > threshold -> 1
            dragged < -threshold -> -1
            else -> 0
        }
        val target = (from + by).coerceIn(0, maxOf(0, pages - 1))
        if (target == from) scrollToPage(from) else goToPage(target)
    }

    /**
     * L2 and R2 jump one page back or forward from the focused cell (Cocoon-like): a paged grid ([paged]) turns its
     * page, a free grid scrolls to the cell. `true` when the key was one of them and there was somewhere to go.
     */
    fun jump(key: Key, paged: Boolean, scope: CoroutineScope): Boolean {
        val shoulder = key == Key.ButtonR2 || key == Key.ButtonL2
        val target = if (shoulder) jumpTarget(focusedIndex(), keys.size, columns, rows, key == Key.ButtonR2) else null
        target ?: return false
        scope.launch {
            if (paged) {
                goTo(target)
            } else {
                launch { memory.requesterOf(keys[target]).requestSoon() }
                grid.animateScrollToItem(target)
            }
        }
        return true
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
    val pager = rememberGridJumper(grid, memory, keys, columns)
    val focused = pager.focusedIndex()
    val rows = pager.rows
    LaunchedEffect(on, focused, rows) {
        // A page turn in progress already goes to the page of the focused cell: do not restart it.
        val ready = on && focused >= 0 && rows > 0
        if (ready && !grid.isScrollInProgress) pager.scrollToPage(pageOf(focused, columns, rows))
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

/**
 * Bring-into-view that never scrolls: in a paged grid the pager owns the scrolling, and the automatic scroll
 * to a newly focused cell would fight its animation (and make the cursor arrive late or jump).
 */
@OptIn(ExperimentalFoundationApi::class)
private val PagerBringIntoView = object : BringIntoViewSpec {
    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float = 0f
}

/**
 * Bring-into-view of a free grid (Cocoon-like): the focused cell is scrolled to the middle of the grid, so the cursor
 * stays still and the grid moves under it, in [ms] (the page-turn time at the user's animation speed).
 */
@OptIn(ExperimentalFoundationApi::class)
private class CentredBringIntoView(ms: Int) : BringIntoViewSpec {
    /** The same easing as a page turn, without the bounce of the default spring. */
    override val scrollAnimationSpec = tween<Float>(ms, easing = FastOutSlowInEasing)

    override fun calculateScrollDistance(offset: Float, size: Float, containerSize: Float): Float =
        centringDistance(offset, size, containerSize)
}

/** The paging state of [grid] whatever the setting: L2 and R2 jump with it even when the grid scrolls freely. */
@Composable
fun rememberGridJumper(grid: LazyGridState, memory: FocusMemory, keys: List<String>, columns: Int): GridPager {
    val turnMs = motionMs(PAGE_TURN_MS)
    return remember(grid, memory, keys, columns, turnMs) { GridPager(grid, memory, keys, columns, turnMs) }
}

/**
 * Wraps a grid: turns the page on D-pad presses past its edge, jumps a page with L2 and R2 ([jumper], also on a free
 * grid, which keeps the focused cell in its middle) and draws the page arrows over its right side.
 */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun PagingFrame(
    pager: GridPager?,
    modifier: Modifier = Modifier,
    jumper: GridPager? = pager,
    content: @Composable BoxScope.() -> Unit,
) {
    val scope = rememberCoroutineScope()
    val keyed = modifier.onPreviewKeyEvent {
        it.type == KeyEventType.KeyDown &&
            (jumper?.jump(it.key, pager != null, scope) == true || pager?.turn(it.key, scope) == true)
    }
    Box(keyed.then(if (pager == null) Modifier else Modifier.swipePages(pager, scope)).fillMaxSize()) {
        val centred = remember(jumper?.turnMs) { CentredBringIntoView(jumper?.turnMs ?: PAGE_TURN_MS) }
        val spec = if (pager == null) centred else PagerBringIntoView
        CompositionLocalProvider(LocalBringIntoViewSpec provides spec, content = { content() })
        if (pager != null && pager.pages > 1) PageArrows(pager, scope, Modifier.align(Alignment.CenterEnd))
    }
}

/**
 * The finger turns the pages too: the grid follows a vertical drag, then [GridPager.settle] lands it on the
 * next or previous page, or back on the one it left. A tap on a tile is not a drag and still opens it.
 */
private fun Modifier.swipePages(pager: GridPager, scope: CoroutineScope) = pointerInput(pager) {
    val threshold = SWIPE_PAGE.toPx()
    var from = 0
    var dragged = 0f
    detectVerticalDragGestures(
        onDragStart = {
            from = pager.page
            dragged = 0f
        },
        onDragEnd = { scope.launch { pager.settle(from, dragged, threshold) } },
        onDragCancel = { scope.launch { pager.settle(from, 0f, threshold) } },
    ) { change, dy ->
        change.consume()
        dragged -= dy
        pager.grid.dispatchRawDelta(-dy)
    }
}

/** How far the finger must drag the grid for it to turn the page instead of going back. */
private val SWIPE_PAGE = 56.dp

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
