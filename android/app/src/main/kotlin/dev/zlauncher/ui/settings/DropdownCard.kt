package dev.zlauncher.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.ui.pad.FocusCursor
import dev.zlauncher.ui.theme.LocalZTheme

/** Most options an open dropdown shows at once; with more, the shown window follows the highlighted one. */
internal const val VISIBLE_OPTIONS = 6

/** Width of the card of an open dropdown: wider than its pill, so the names of packs and themes fit. */
private val CARD_WIDTH = 300.dp

/** Height of one option in the card. */
private val OPTION_HEIGHT = 46.dp

/** Shape of the card. */
private val CardShape = RoundedCornerShape(18.dp)

/**
 * The first option to show so that [highlighted] is in a window of [visible] options out of [total], moving the window
 * [first] as little as possible: it stays put while the highlight is inside it and slides when the highlight leaves it
 * (also when it wraps from the last option to the first).
 */
internal fun optionWindowStart(first: Int, highlighted: Int, total: Int, visible: Int = VISIBLE_OPTIONS): Int {
    if (total <= visible) return 0
    val moved = when {
        highlighted < first -> highlighted
        highlighted >= first + visible -> highlighted - visible + 1
        else -> first
    }
    return moved.coerceIn(0, total - visible)
}

/**
 * The open dropdown, the way Cocoon draws it: a card under the pill at the right of the row, the options one under the
 * other with a line between them, the highlighted one framed by the cursor and in the accent colour, a check on the one
 * in use. A long list shows [VISIBLE_OPTIONS] at a time with an arrow where more are hidden.
 */
@Composable
fun DropdownCard(dropdown: Control.Dropdown, highlighted: Int, modifier: Modifier = Modifier) {
    val theme = LocalZTheme.current
    val total = dropdown.options.size
    val window = remember { mutableIntStateOf(optionWindowStart(0, dropdown.selected, total)) }
    val first = optionWindowStart(window.intValue, highlighted, total)
    SideEffect { window.intValue = first }
    val last = minOf(total, first + VISIBLE_OPTIONS)
    Column(
        modifier
            .width(CARD_WIDTH)
            .background(theme.cardBrush(), CardShape)
            .border(1.dp, theme.tileBorder, CardShape)
            .padding(horizontal = 14.dp, vertical = 4.dp),
    ) {
        MoreArrow(Icons.Rounded.KeyboardArrowUp, first > 0)
        for (index in first until last) {
            if (index > first) Box(Modifier.fillMaxWidth().height(1.dp).background(theme.textPrimary.copy(alpha = 0.18f)))
            OptionItem(dropdown.options[index], focused = index == highlighted, inUse = index == dropdown.selected)
        }
        MoreArrow(Icons.Rounded.KeyboardArrowDown, last < total)
    }
}

/** One option: its name on one line, the cursor around it when [focused], a check when it is the one [inUse]. */
@Composable
private fun OptionItem(text: String, focused: Boolean, inUse: Boolean) {
    val theme = LocalZTheme.current
    Box(Modifier.fillMaxWidth().height(OPTION_HEIGHT), contentAlignment = Alignment.CenterStart) {
        Text(
            text,
            Modifier.padding(start = 6.dp, end = 28.dp),
            color = if (focused) theme.accentStart else theme.textPrimary.copy(alpha = 0.85f),
            fontSize = 16.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (inUse) Icon(Icons.Rounded.Check, null, Modifier.align(Alignment.CenterEnd).size(18.dp), tint = theme.accentStart)
        if (focused) FocusCursor(Modifier.matchParentSize(), 4.dp, 14.dp)
    }
}

/** The arrow that says more options are hidden above or below; the room stays empty when [shown] is false. */
@Composable
private fun MoreArrow(icon: ImageVector, shown: Boolean) {
    Box(Modifier.fillMaxWidth().height(14.dp), contentAlignment = Alignment.Center) {
        if (shown) Icon(icon, null, Modifier.size(18.dp), tint = LocalZTheme.current.accentStart)
    }
}
