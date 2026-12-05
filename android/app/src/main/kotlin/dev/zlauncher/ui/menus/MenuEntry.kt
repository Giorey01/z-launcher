package dev.zlauncher.ui.menus

import dev.zlauncher.ui.pad.motionMs
import dev.zlauncher.ui.pad.MENU_IN_MS
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowRight
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.graphics.Shape
import dev.zlauncher.ui.glyphs.GlyphMark
import dev.zlauncher.ui.glyphs.PadKey
import dev.zlauncher.ui.pad.FocusCursor
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.TileSurface
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

import androidx.compose.foundation.shape.CircleShape
import androidx.compose.ui.graphics.Color

/** One entry of a menu: its icon, its text, and whether it opens a submenu. */
data class MenuEntry(
    /** Icon at the left, drawn in the accent colour. */
    val icon: ImageVector,
    /** The text. */
    val label: String,
    /** Shows a right arrow: the entry opens a submenu. */
    val submenu: Boolean = false,
    /** Optional gamepad button hint, drawn in the glyphs of the controller in use. */
    val badge: PadKey? = null,
    /** What A does. */
    val onSelect: () -> Unit,
)

/** How far a menu slides while it appears. */
private val MENU_SLIDE = 40.dp

/** Thickness of the separator between rows. */
private val SEPARATOR = 1.5.dp

/** Smallest height a row shrinks to so that a long menu fits the screen before it has to scroll. */
private val MIN_ROW = 44.dp

/** Space kept above and below the panel, besides the system bars and the display cutout. */
private val EDGE_GAP = 8.dp

/**
 * The height of a row so that [count] rows and their separators fit in [available]: [wanted] when they do, else the
 * rows shrink down to [MIN_ROW] (below that the panel scrolls).
 */
fun fittedRowHeight(count: Int, wanted: Dp, available: Dp): Dp {
    if (count <= 0) return wanted
    val room = (available - SEPARATOR * (count - 1)) / count
    return minOf(wanted, maxOf(room, minOf(MIN_ROW, wanted)))
}

/**
 * A menu: a themed panel of [shape] with the entries one under the other, dark separators between them, and the
 * cursor brackets around the focused row. The cursor is drawn outside the panel's clip so it may overhang the
 * edge, as it does in the reference. The first row takes the focus when the menu appears or when [resetKey]
 * changes (a submenu replaced the entries). [rowHeight] is the height a row would like: the panel stays inside the
 * system bars, shrinks the rows to fit and, when even the smallest rows do not, scrolls with the focus. It appears
 * by sliding in from the side of [enterFrom] (-1 the left edge, 1 the right) while it fades in. [fullHeight] makes
 * the panel run from the top of the screen to the bottom, its rows at the top, as a side panel does.
 */
@Composable
fun MenuPanel(
    entries: List<MenuEntry>,
    rowHeight: Dp,
    resetKey: Any,
    shape: Shape,
    modifier: Modifier = Modifier,
    elevation: Dp = 12.dp,
    enterFrom: Float = 1f,
    fullHeight: Boolean = false,
) {
    val first = remember { FocusRequester() }
    val shown = remember { Animatable(0f) }
    val inMs = motionMs(MENU_IN_MS)
    LaunchedEffect(Unit) { shown.animateTo(1f, tween(inMs, easing = FastOutSlowInEasing)) }
    var focused by remember { mutableIntStateOf(0) }
    LaunchedEffect(resetKey) {
        focused = 0
        first.requestSoon()
    }
    val slide = with(LocalDensity.current) { MENU_SLIDE.toPx() }
    BoxWithConstraints(
        modifier.then(if (fullHeight) Modifier.fillMaxHeight() else Modifier.windowInsetsPadding(WindowInsets.safeDrawing).padding(vertical = EDGE_GAP))
            .graphicsLayer { alpha = shown.value; translationX = (1f - shown.value) * slide * enterFrom },
    ) {
        val row = fittedRowHeight(entries.size, rowHeight, maxHeight)
        val scroll = rememberScrollState()
        ZPanel(Modifier.fillMaxWidth().then(if (fullHeight) Modifier.fillMaxHeight() else Modifier), shape, elevation) {
            Column(Modifier.verticalScroll(scroll)) {
                entries.forEachIndexed { index, entry ->
                    if (index > 0) Box(Modifier.fillMaxWidth().height(SEPARATOR).background(LocalZTheme.current.innerDark))
                    MenuRow(entry, row, if (index == 0) Modifier.focusRequester(first) else Modifier) { focused = index }
                }
            }
        }
        if (focused in entries.indices) {
            val step = with(LocalDensity.current) { ((row + SEPARATOR) * focused).roundToPx() }
            Box(Modifier.offset { IntOffset(0, step - scroll.value) }.fillMaxWidth().height(row)) {
                FocusCursor(Modifier.matchParentSize(), 4.dp, row / 2 + 4.dp)
            }
        }
    }
}

/** A row: icon, text, optional badge, optional arrow. The panel draws the cursor. */
@Composable
private fun MenuRow(entry: MenuEntry, height: Dp, modifier: Modifier, onFocused: () -> Unit) {
    val theme = LocalZTheme.current
    PadTile(
        entry.onSelect,
        modifier.fillMaxWidth().height(height),
        surface = TileSurface.NONE,
        showCursor = false,
        onFocused = onFocused,
    ) { focused ->
        Row(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(entry.icon, null, Modifier.size(height * 0.5f), tint = theme.accentStart)
            Text(
                entry.label,
                Modifier.weight(1f).padding(start = 16.dp),
                color = theme.textPrimary.copy(alpha = if (focused) 0.95f else 0.75f),
                fontSize = 16.sp,
                fontWeight = FontWeight.SemiBold,
            )
            entry.badge?.let { MenuBadge(it) }
            if (entry.submenu) {
                Icon(Icons.AutoMirrored.Rounded.ArrowRight, null, Modifier.size(24.dp), tint = theme.textPrimary.copy(alpha = 0.5f))
            }
        }
    }
}

/** A small circle badge showing the button shortcut of an entry. */
@Composable
private fun MenuBadge(badge: PadKey) {
    val theme = LocalZTheme.current
    Box(
        Modifier.size(24.dp).background(Color.Black.copy(alpha = 0.28f), CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        GlyphMark(badge, theme.textPrimary.copy(alpha = 0.55f), 24.dp)
    }
}
