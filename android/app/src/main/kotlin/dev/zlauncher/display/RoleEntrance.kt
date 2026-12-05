package dev.zlauncher.display

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import dev.zlauncher.ui.pad.motion

/** How long the content of a display takes to come in after the two screens swapped, at normal speed. */
private const val SWAP_IN_MS = 320

/** How far the new content of a display travels as it comes in. */
private val SWAP_TRAVEL = 120.dp

/**
 * The content of a display, which comes in when the display changes between the grid and the hero (X swaps the two
 * screens): it slides from the side of the other screen ([fromBelow] on the upper one) while it fades in. The first
 * role a window gets, and a change to or from the single screen, show at once. Only the new content is drawn, so the
 * screen that leaves is never composed twice.
 */
@Composable
fun RoleEntrance(role: Role, fromBelow: Boolean, content: @Composable () -> Unit) {
    val last = remember { arrayOfNulls<Role>(1) }
    val swapped = last[0].let { it != null && it != role && it != Role.SINGLE && role != Role.SINGLE }
    last[0] = role
    // A new animation for each role, hidden from its first frame when it comes from a swap.
    val shown = remember(role) { Animatable(if (swapped) 0f else 1f) }
    val travel = with(LocalDensity.current) { SWAP_TRAVEL.toPx() } * if (fromBelow) 1f else -1f
    val spec = motion<Float>(SWAP_IN_MS)
    LaunchedEffect(shown) { shown.animateTo(1f, spec) }
    Box(
        Modifier.fillMaxSize().graphicsLayer {
            alpha = shown.value
            translationY = (1f - shown.value) * travel
        },
    ) { content() }
}
