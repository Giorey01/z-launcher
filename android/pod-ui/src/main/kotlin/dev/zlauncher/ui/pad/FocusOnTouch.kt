package dev.zlauncher.ui.pad

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.pointer.pointerInput

/**
 * A finger down on this element moves the focus to it, as the D-pad would: the cursor is always on the
 * last element used, by pad or by touch. Put it before the element's `clickable` (or `focusable`), which is
 * the focus target it asks for; the touch is only watched, so the click still happens.
 */
@Composable
fun Modifier.focusOnTouch(): Modifier {
    val self = remember { FocusRequester() }
    return focusRequester(self).pointerInput(Unit) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false)
            // Not attached yet, or not focusable now (a menu over it): the touch keeps its usual effect.
            runCatching { self.requestFocus() }
        }
    }
}
