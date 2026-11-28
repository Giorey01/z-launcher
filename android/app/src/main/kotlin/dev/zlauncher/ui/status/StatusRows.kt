package dev.zlauncher.ui.status

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEvent
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme

/** Height of the bar of a slider. */
private val BAR_HEIGHT = 8.dp

/** Largest share of the text lines a row of the status panel shows before cutting. */
private const val SUB_LINES = 3

/**
 * One row of the status panel: an icon, a [title] and a [sub] line, and an optional [trailing] text. A (or a tap)
 * runs [onClick]; [onKey] sees the other keys first (X on a notification, left and right on a slider).
 */
@Composable
internal fun StatusRow(
    icon: ImageVector,
    title: String,
    sub: String?,
    modifier: Modifier = Modifier,
    trailing: String? = null,
    onKey: ((KeyEvent) -> Boolean)? = null,
    below: (@Composable () -> Unit)? = null,
    onClick: () -> Unit,
) {
    val theme = LocalZTheme.current
    val keys = if (onKey == null) Modifier else Modifier.onKeyEvent { onKey(it) }
    PadTile(onClick, modifier.fillMaxWidth().then(keys)) { focused ->
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, null, Modifier.size(26.dp), tint = theme.accentStart)
            Column(Modifier.weight(1f).padding(start = 14.dp)) {
                Text(
                    title,
                    color = theme.textPrimary.copy(alpha = if (focused) 1f else 0.85f),
                    fontSize = 16.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                sub?.let { Text(it, color = theme.textSecondary, fontSize = 13.sp, maxLines = SUB_LINES, overflow = TextOverflow.Ellipsis) }
                below?.invoke()
            }
            trailing?.let { Text(it, color = theme.textSecondary, fontSize = 14.sp, modifier = Modifier.padding(start = 8.dp)) }
        }
    }
}

/**
 * A row with a slider under the title: [fraction] `0..1` is how far the bar is full and [valueText] the number
 * beside it. Left and right call [onStep] with -1 and +1 (held, they repeat); A steps up by one.
 */
@Composable
internal fun SliderRow(
    icon: ImageVector,
    title: String,
    fraction: Float,
    valueText: String,
    modifier: Modifier = Modifier,
    onStep: (Int) -> Unit,
) {
    val theme = LocalZTheme.current
    val sideKeys: (KeyEvent) -> Boolean = { event ->
        val delta = when (event.key) {
            Key.DirectionLeft -> -1
            Key.DirectionRight -> 1
            else -> 0
        }
        (delta != 0).also { if (it && event.type == KeyEventType.KeyDown) onStep(delta) }
    }
    val bar: @Composable () -> Unit = {
        Box(Modifier.fillMaxWidth().padding(top = 8.dp).height(BAR_HEIGHT).background(theme.innerDark, RoundedCornerShape(50))) {
            Box(Modifier.fillMaxHeight().fillMaxWidth(fraction.coerceIn(0f, 1f)).background(theme.accentBrush(), RoundedCornerShape(50)))
        }
    }
    StatusRow(icon, title, null, modifier, valueText, sideKeys, bar) { onStep(1) }
}

/** A small heading above a group of rows. */
@Composable
internal fun StatusHeading(text: String) {
    Text(
        text,
        color = LocalZTheme.current.textSecondary,
        fontSize = 13.sp,
        fontWeight = FontWeight.Bold,
        modifier = Modifier.fillMaxWidth().padding(start = 6.dp, top = 12.dp, bottom = 2.dp),
    )
}

/** A line of text that cannot be focused. */
@Composable
internal fun StatusNote(text: String) {
    Text(text, color = LocalZTheme.current.textSecondary, fontSize = 14.sp, modifier = Modifier.fillMaxWidth().padding(6.dp))
}
