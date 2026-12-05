package dev.zlauncher.ui.home

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalFocusManager
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.MENU_IN_MS
import dev.zlauncher.ui.pad.motion
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.theme.LocalZTheme

/**
 * A screen with the dock at its top ([onTop]) or bottom and [content] in the rest. With the dock auto-hide setting
 * on (and not [keepShown], used when nothing else can take the focus), the dock is folded away while the focus is
 * elsewhere and the content takes its room: pressing towards it when no element is there unfolds it and puts the
 * focus on it (the slot used last, else All apps); leaving it folds it again.
 */
@Composable
fun DockFrame(
    memory: FocusMemory,
    onTop: Boolean,
    keepShown: Boolean,
    dock: @Composable () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val autoHide = LocalZTheme.current.settings.dockAutoHide && !keepShown
    var open by remember { mutableStateOf(false) }
    val focus = LocalFocusManager.current
    LaunchedEffect(open) {
        if (open) memory.requesterOf(memory.lastWhere { it.startsWith("dock:") } ?: DOCK_ALL_APPS_KEY).requestSoon()
    }
    val shown = !autoHide || open
    val bar: @Composable () -> Unit = { FoldingDock(shown, { open = false }, dock) }
    val direction = if (onTop) FocusDirection.Up else FocusDirection.Down
    Column(Modifier.fillMaxSize()) {
        if (onTop) bar()
        Column(
            Modifier.weight(1f).onKeyEvent { event ->
                // Move as the D-pad would; only when there is nothing that way does the dock come out.
                !shown && event.goesTo(direction) && (focus.moveFocus(direction) || true.also { open = true })
            },
            content = content,
        )
        if (!onTop) bar()
    }
}

/** Whether this is the first press of the D-pad toward [direction] (up or down). */
private fun androidx.compose.ui.input.key.KeyEvent.goesTo(direction: FocusDirection): Boolean =
    type == KeyEventType.KeyDown && key == if (direction == FocusDirection.Up) Key.DirectionUp else Key.DirectionDown

/** The dock, unfolding and fading in while [shown]; [onLeave] runs when the focus leaves it after having been in it. */
@Composable
private fun FoldingDock(shown: Boolean, onLeave: () -> Unit, dock: @Composable () -> Unit) {
    var held by remember { mutableStateOf(false) }
    AnimatedVisibility(
        shown,
        enter = expandVertically(motion(MENU_IN_MS)) + fadeIn(motion(MENU_IN_MS)),
        exit = shrinkVertically(motion(MENU_IN_MS)) + fadeOut(motion(MENU_IN_MS)),
    ) {
        Box(
            Modifier.onFocusChanged {
                if (it.hasFocus) {
                    held = true
                } else if (held) {
                    held = false
                    onLeave()
                }
            },
        ) { dock() }
    }
}
