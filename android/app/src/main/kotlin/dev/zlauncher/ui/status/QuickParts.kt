package dev.zlauncher.ui.status

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toBitmap
import dev.zlauncher.R
import dev.zlauncher.status.AgeUnit
import dev.zlauncher.status.NotificationAge
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** Side of a round toggle of the quick panel. */
private val TOGGLE_SIZE = 52.dp

/** Scale of the toggle or row the pad is on. */
private const val FOCUS_SCALE = 1.08f

/** Height of the bar of a slider. */
private val BAR_HEIGHT = 10.dp

/** Side of an app icon on a notification card, in dp and in pixels as decoded. */
private val APP_ICON_SIZE = 38.dp

/** Side of a decoded app icon, in pixels. */
private const val APP_ICON_PX = 96

/** One round toggle of the quick panel's top row. */
internal class QuickToggle(
    /** Its icon. */
    val icon: ImageVector,
    /** On: drawn filled with the accent. */
    val active: Boolean,
    /** What it is, shown under the row while the pad is on it. */
    val caption: String,
    /** What A (or a tap) does. */
    val onClick: () -> Unit,
)

/** One slider of the quick panel: a [fraction] `0..1` between a dim and a bright icon. */
internal class QuickSlider(
    /** The icon at the left (low end). */
    val low: ImageVector,
    /** The icon at the right (high end). */
    val high: ImageVector,
    /** How far the bar is full. */
    val fraction: Float,
    /** Moves the slider by -1 or +1 step (Left and Right). */
    val onStep: (Int) -> Unit,
    /** Sets the slider to a fraction, from a touch or a drag. */
    val onSet: (Float) -> Unit,
)

/** One row of the list under the sliders: a notification card, or a row that asks for a permission. */
internal class QuickEntry(
    /** Icon of a row without an app icon. */
    val icon: ImageVector,
    /** Package whose icon a notification shows, `null` for a permission row. */
    val packageName: String?,
    /** First line. */
    val title: String,
    /** Second line, `null` for none. */
    val sub: String?,
    /** The age of a notification, `null` for a permission row. */
    val age: NotificationAge?,
    /** What A (or a tap) does. */
    val onClick: () -> Unit,
    /** Key to dismiss the notification with X, `null` when it cannot be dismissed (or is a permission row). */
    val dismissKey: String? = null,
)

/** The border and the scale of the item the pad is on. */
@Composable
private fun focusLook(focused: Boolean, shape: androidx.compose.ui.graphics.Shape): Modifier {
    val theme = LocalZTheme.current
    return if (focused) Modifier.scale(FOCUS_SCALE).border(2.dp, theme.textPrimary, shape) else Modifier
}

/** A round toggle: filled with the accent when [toggle] is active, neutral otherwise; [focused] when the pad is on it. */
@Composable
internal fun QuickToggleButton(toggle: QuickToggle, focused: Boolean, onTap: () -> Unit) {
    val theme = LocalZTheme.current
    val off = Brush.linearGradient(listOf(theme.toggleOffStart, theme.toggleOffEnd))
    val background = if (toggle.active) theme.accentBrush() else off
    Box(
        Modifier.size(TOGGLE_SIZE).then(focusLook(focused, CircleShape)).clip(CircleShape).background(background).clickable(onClick = onTap),
        contentAlignment = Alignment.Center,
    ) {
        Icon(toggle.icon, null, Modifier.size(26.dp), tint = if (toggle.active) theme.textPrimary else theme.iconTint)
    }
}

/** A slider row: dim icon, the bar, bright icon. A tap or a drag on the bar sets it; the pad steps it. */
@Composable
internal fun QuickSliderRow(slider: QuickSlider, focused: Boolean, onFocus: () -> Unit) {
    val theme = LocalZTheme.current
    var width by remember { mutableIntStateOf(1) }
    val shape = RoundedCornerShape(50)
    Row(
        Modifier.fillMaxWidth().then(focusLook(focused, shape)).padding(horizontal = 14.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(slider.low, null, Modifier.size(22.dp), tint = theme.textSecondary)
        Box(
            Modifier.weight(1f).padding(horizontal = 12.dp).height(BAR_HEIGHT * 3).onSizeChanged { width = it.width.coerceAtLeast(1) }
                .pointerInput(slider) {
                    detectTapGestures { onFocus(); slider.onSet(it.x / width) }
                }
                .pointerInput(slider) {
                    detectHorizontalDragGestures(onDragStart = { onFocus() }) { change, _ -> slider.onSet(change.position.x / width) }
                },
            contentAlignment = Alignment.CenterStart,
        ) {
            Box(Modifier.fillMaxWidth().height(BAR_HEIGHT).clip(shape).background(theme.innerDark)) {
                Box(Modifier.fillMaxHeight().fillMaxWidth(slider.fraction.coerceIn(0f, 1f)).background(theme.accentBrush()))
            }
        }
        Icon(slider.high, null, Modifier.size(22.dp), tint = theme.textPrimary)
    }
}

/** A card of the list: the app icon (or a lock-like [QuickEntry.icon]), the title, one line of text and the age. */
@Composable
internal fun QuickEntryCard(entry: QuickEntry, focused: Boolean, onTap: () -> Unit) {
    val theme = LocalZTheme.current
    val shape = RoundedCornerShape(16.dp)
    Row(
        Modifier.fillMaxWidth().then(focusLook(focused, shape)).clip(shape).background(theme.tileBackground).clickable(onClick = onTap)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        EntryIcon(entry)
        Column(Modifier.weight(1f).padding(horizontal = 12.dp), Arrangement.spacedBy(2.dp)) {
            Text(entry.title, color = theme.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val subLines = if (entry.age == null) 2 else 1
            entry.sub?.let { Text(it, color = theme.textSecondary, fontSize = 13.sp, maxLines = subLines, overflow = TextOverflow.Ellipsis) }
        }
        entry.age?.let { Text(ageText(it), color = theme.textSecondary, fontSize = 13.sp) }
    }
}

/** The icon of a card: the icon of the app that posted the notification, else the entry's own vector. */
@Composable
private fun EntryIcon(entry: QuickEntry) {
    val theme = LocalZTheme.current
    val bitmap = entry.packageName?.let { appIcon(it) }
    if (bitmap != null) {
        androidx.compose.foundation.Image(bitmap, null, Modifier.size(APP_ICON_SIZE).clip(RoundedCornerShape(10.dp)))
    } else {
        Icon(entry.icon, null, Modifier.size(APP_ICON_SIZE * 0.7f), tint = theme.accentStart)
    }
}

/** The icon of [packageName], read off the main thread; `null` until it is read or when the app is gone. */
@Composable
private fun appIcon(packageName: String): ImageBitmap? {
    val context = LocalContext.current
    val icon = produceState<ImageBitmap?>(null, packageName) {
        value = withContext(Dispatchers.IO) {
            try {
                context.packageManager.getApplicationIcon(packageName).toBitmap(APP_ICON_PX, APP_ICON_PX).asImageBitmap()
            } catch (_: android.content.pm.PackageManager.NameNotFoundException) {
                null
            }
        }
    }
    return icon.value
}

/** The age as the card writes it, in the language of the app ("6m", "2w"). */
@Composable
private fun ageText(age: NotificationAge): String = when (age.unit) {
    AgeUnit.NOW -> stringResource(R.string.status_age_now)
    AgeUnit.MINUTE -> stringResource(R.string.status_age_minutes, age.value)
    AgeUnit.HOUR -> stringResource(R.string.status_age_hours, age.value)
    AgeUnit.DAY -> stringResource(R.string.status_age_days, age.value)
    AgeUnit.WEEK -> stringResource(R.string.status_age_weeks, age.value)
}
