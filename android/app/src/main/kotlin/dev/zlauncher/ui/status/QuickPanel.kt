package dev.zlauncher.ui.status

import dev.zlauncher.ui.pad.motionMs
import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.remember
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.QUICK_BRIGHTNESS
import dev.zlauncher.nav.QUICK_FIRST_ENTRY
import dev.zlauncher.nav.QUICK_TOGGLES
import dev.zlauncher.nav.QUICK_VOLUME
import dev.zlauncher.nav.QuickControls
import dev.zlauncher.status.NotificationFeed
import dev.zlauncher.ui.hero.StatusPillRow
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** Share of the screen width the quick panel takes. */
private const val PANEL_WIDTH = 0.48f

/** Milliseconds the panel takes to unfold from the pill. */
private const val OPEN_MS = 220

/** Height of the panel, as a share of its own, when it starts to unfold. */
private const val OPEN_FROM_HEIGHT = 0.25f

/** Width of the panel, as a share of its own, when it starts to unfold. */
private const val OPEN_FROM_WIDTH = 0.8f

/** Darkness of the layer behind the open panel. */
private const val SCRIM_ALPHA = 0.3f

/** Share of the screen height the quick panel may take before its list scrolls. */
private const val PANEL_MAX_HEIGHT = 0.85f

/** What the panel needs from its surroundings to carry out a control: the context, the state and a way to ask a permission. */
internal class PanelActions(
    /** The context that starts the system screens. */
    val context: Context,
    /** The state shown, read again after each change. */
    val state: StatusState,
    /** Asks the user for a runtime permission. */
    val askPermission: (String) -> Unit,
) {
    /** Opens a system screen; a device that has none of it does nothing. */
    fun open(intent: Intent) {
        try {
            context.startActivity(intent)
        } catch (_: android.content.ActivityNotFoundException) {
            // The device has no such screen: nothing to open.
        }
    }
}

/** What the keys do on the panel on screen, built from the lists it shows. */
private class PanelControls(
    /** The five toggles. */
    val toggles: List<QuickToggle>,
    /** The brightness and volume sliders. */
    val sliders: List<QuickSlider>,
    /** The list rows. */
    val entries: List<QuickEntry>,
    /** Plays a sound. */
    val play: (SoundAction) -> Unit,
) : QuickControls {
    /** The rows under the sliders. */
    override val entryCount: Int get() = entries.size

    /** A on a toggle or a row. */
    override fun activate(index: Int) {
        when {
            index < QUICK_TOGGLES -> toggles[index].onClick()
            index >= QUICK_FIRST_ENTRY -> entries.getOrNull(index - QUICK_FIRST_ENTRY)?.onClick?.invoke()
        }
    }

    /** Left or Right on a slider. */
    override fun step(index: Int, delta: Int) {
        sliders.getOrNull(index - QUICK_BRIGHTNESS)?.onStep?.invoke(delta)
    }

    /** X on a notification. */
    override fun dismiss(index: Int) {
        val key = entries.getOrNull(index - QUICK_FIRST_ENTRY)?.dismissKey
        if (key != null) {
            play(SoundAction.BACK)
            NotificationFeed.dismiss(key)
        }
    }
}

/**
 * The quick panel (RF-68): the status pill unfolds downward into a card at the top right corner, 40% of the width,
 * with the pill as its header. Under it the quick toggles, the brightness and volume sliders and the notifications.
 * [top] and [end] are where the pill sits, so the header takes its place. Opened with R1 from the Home and closed with
 * B or R1; the pad moves through [AppViewModel.quickPanel] because the window that draws it may not get the keys.
 * A permission is asked only when the user uses the control that needs it, and the row says why before.
 */
@Composable
fun QuickPanel(app: AppViewModel, top: Dp, end: Dp) {
    val context = LocalContext.current
    val state = rememberStatusState()
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { state.refresh() }
    val actions = PanelActions(context, state, launcher::launch)
    val rows by NotificationFeed.rows.collectAsState()
    val toggles = quickToggles(app, actions)
    val sliders = quickSliders(app, actions)
    val entries = quickEntries(app, actions, rows)
    SideEffect { app.quickPanel.controls = PanelControls(toggles, sliders, entries, app::play) }
    DisposableEffect(Unit) { onDispose { app.quickPanel.controls = null } }
    val maxHeight = LocalConfiguration.current.screenHeightDp.dp * PANEL_MAX_HEIGHT
    val open = remember { Animatable(0f) }
    val openMs = motionMs(OPEN_MS)
    LaunchedEffect(Unit) { open.animateTo(1f, tween(openMs, easing = FastOutSlowInEasing)) }
    Box(
        Modifier.fillMaxSize().drawBehind { drawRect(Color.Black.copy(alpha = SCRIM_ALPHA * open.value)) }
            .pointerInput(Unit) { detectTapGestures { app.overlay = null } },
    ) {
        ZPanel(
            Modifier.align(Alignment.TopEnd).padding(top = top, end = end).fillMaxWidth(PANEL_WIDTH).heightIn(max = maxHeight)
                .unfolding { open.value }
                .pointerInput(Unit) { detectTapGestures { } },
            RoundedCornerShape(24.dp),
        ) {
            Column(Modifier.padding(12.dp), Arrangement.spacedBy(8.dp)) {
                StatusPillRow(Modifier.align(Alignment.End).padding(horizontal = 2.dp))
                ToggleRow(app, toggles)
                sliders.forEachIndexed { i, slider ->
                    val item = QUICK_BRIGHTNESS + i
                    QuickSliderRow(slider, app.quickPanel.index == item) { app.quickPanel.focus(item) }
                }
                EntryList(app, entries)
                Text(stringResource(R.string.status_hint), color = LocalZTheme.current.textSecondary, fontSize = 11.sp)
            }
        }
    }
}

/**
 * The panel unfolding from the pill in the top right corner: it grows from a strip of the pill's
 * height to its full size and fades in, as [progress] goes from 0 to 1.
 */
private fun Modifier.unfolding(progress: () -> Float) = graphicsLayer {
    val p = progress()
    transformOrigin = TransformOrigin(1f, 0f)
    scaleX = OPEN_FROM_WIDTH + (1f - OPEN_FROM_WIDTH) * p
    scaleY = OPEN_FROM_HEIGHT + (1f - OPEN_FROM_HEIGHT) * p
    alpha = p
}

/** The top row of round toggles and, under it, what the focused one is. */
@Composable
private fun ToggleRow(app: AppViewModel, toggles: List<QuickToggle>) {
    val index = app.quickPanel.index
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), Arrangement.SpaceEvenly) {
        toggles.forEachIndexed { i, toggle ->
            QuickToggleButton(toggle, index == i) {
                app.quickPanel.focus(i)
                app.play(SoundAction.SELECT)
                toggle.onClick()
            }
        }
    }
    val caption = toggles.getOrNull(index)?.caption ?: toggles.getOrNull(app.quickPanel.lastToggle)?.caption.orEmpty()
    Text(caption, color = LocalZTheme.current.textSecondary, fontSize = 12.sp, maxLines = 2, modifier = Modifier.padding(horizontal = 6.dp))
}

/** The scrollable list of cards; the focused card is scrolled into view. */
@Composable
private fun ColumnScope.EntryList(app: AppViewModel, entries: List<QuickEntry>) {
    val list = rememberLazyListState()
    val index = app.quickPanel.index
    LaunchedEffect(index) { list.reveal(index - QUICK_FIRST_ENTRY) }
    LazyColumn(Modifier.fillMaxWidth().weight(1f, fill = false), list, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        itemsIndexed(entries) { i, entry ->
            val item = QUICK_FIRST_ENTRY + i
            QuickEntryCard(entry, index == item) {
                app.quickPanel.focus(item)
                app.play(SoundAction.SELECT)
                entry.onClick()
            }
        }
        if (entries.none { it.age != null }) {
            item { NoNotifications() }
        }
    }
}

/** Scrolls so that the row at [position] is on screen; nothing for a position that is not a row. */
private suspend fun LazyListState.reveal(position: Int) {
    if (position < 0) return
    val visible = layoutInfo.visibleItemsInfo.any { it.index == position }
    if (!visible) animateScrollToItem(position)
}

/** The line that says there are no notifications. */
@Composable
private fun NoNotifications() {
    val text = stringResource(R.string.status_notifications_none)
    Text(text, color = LocalZTheme.current.textSecondary, fontSize = 14.sp, modifier = Modifier.padding(6.dp))
}
