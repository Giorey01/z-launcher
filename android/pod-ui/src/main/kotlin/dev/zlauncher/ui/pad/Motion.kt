package dev.zlauncher.ui.pad

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.TweenSpec
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import dev.zlauncher.core.nativecore.AnimationSpeed
import dev.zlauncher.ui.theme.LocalZTheme
import kotlin.math.roundToInt

/** How long the cursor takes to close in on a newly focused element, and the tile to grow, at normal speed. */
const val FOCUS_MS = 150

/** How long a menu takes to slide in, at normal speed. */
const val MENU_IN_MS = 200

/** How long the screen behind a menu takes to blur, at normal speed. */
const val BLUR_IN_MS = 120

/** Share of the normal durations that the Fast speed keeps. */
private const val FAST_SHARE = 0.5f

/** Share of a normal duration kept at [speed]: all of it, half of it, or none (the change is immediate). */
fun durationShare(speed: AnimationSpeed): Float = when (speed) {
    AnimationSpeed.NORMAL -> 1f
    AnimationSpeed.FAST -> FAST_SHARE
    AnimationSpeed.OFF -> 0f
}

/** [normalMs] scaled by the user's UI animation speed. */
@Composable
fun motionMs(normalMs: Int): Int = (normalMs * durationShare(LocalZTheme.current.settings.animationSpeed)).roundToInt()

/**
 * A tween of [normalMs] at the user's UI animation speed that slows to a stop without passing its target
 * (no spring, no overshoot): the motion the launcher uses for the cursor, the menus and the page turns.
 */
@Composable
fun <T> motion(normalMs: Int): TweenSpec<T> = tween(motionMs(normalMs), easing = FastOutSlowInEasing)
