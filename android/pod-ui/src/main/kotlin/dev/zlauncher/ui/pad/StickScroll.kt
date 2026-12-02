package dev.zlauncher.ui.pad

import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect

/**
 * Where the right stick scrolls: the scrollable content that registered last and is still on screen (a description, a
 * long text of a Pod). Content that the focus already scrolls (lists of tiles) does not need it. Main thread only.
 */
object StickScroll {
    /** The registered contents, the newest last. */
    private val targets = ArrayList<ScrollableState>()

    /** Makes [state] the content the right stick scrolls, until [remove]. */
    fun add(state: ScrollableState) {
        targets.remove(state)
        targets.add(state)
    }

    /** [state] left the screen. */
    fun remove(state: ScrollableState) {
        targets.remove(state)
    }

    /** Scrolls the newest content by [px] (positive goes down); `false` when there is none. */
    fun scrollBy(px: Float): Boolean {
        val target = targets.lastOrNull() ?: return false
        target.dispatchRawDelta(px)
        return true
    }
}

/** While on screen, the right stick scrolls [state] (a `ScrollState` or a lazy list's state). */
@Composable
fun StickScrollTarget(state: ScrollableState) {
    DisposableEffect(state) {
        StickScroll.add(state)
        onDispose { StickScroll.remove(state) }
    }
}
