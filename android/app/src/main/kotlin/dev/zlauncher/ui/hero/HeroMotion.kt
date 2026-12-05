package dev.zlauncher.ui.hero

import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import dev.zlauncher.core.nativecore.AnimationSpeed
import dev.zlauncher.core.nativecore.HeroTransition
import dev.zlauncher.core.nativecore.LogoAnimation
import dev.zlauncher.nav.HeroTarget
import dev.zlauncher.ui.pad.motionMs
import dev.zlauncher.ui.theme.LocalZTheme
import kotlin.math.PI
import kotlin.math.sin

/** How long the top screen takes to change from one element to the next, at normal speed. */
private const val HERO_CHANGE_MS = 240

/** Share of the width the new element slides in from with the Slide transition. */
private const val SLIDE_SHARE = 8

/** Size the new element grows from with the Zoom transition. */
private const val ZOOM_FROM = 0.92f

/** Length of one cycle of a logo animation. */
private const val LOGO_CYCLE_MS = 3600

/** How far the logo rises and sinks with Float. */
private val FLOAT_RISE = 6.dp

/** How much the logo grows with Breathe. */
private const val BREATHE_GROWTH = 0.035f

/** How far the logo leans with Sway, in degrees. */
private const val SWAY_DEGREES = 2.5f

/** The identity of what the top screen shows: a change of it, not of its data, is a transition. */
fun HeroTarget.changeKey(): String = when (this) {
    HeroTarget.None -> "none"
    is HeroTarget.Platform -> "platform:$id"
    is HeroTarget.Game -> "game:${game.id}"
}

/** The transition of the top screen from the `hero_transition` setting, at the user's animation speed. */
@Composable
fun heroTransform(): AnimatedContentTransitionScope<HeroTarget>.() -> ContentTransform {
    val ms = motionMs(HERO_CHANGE_MS)
    val style = LocalZTheme.current.settings.heroTransition
    return {
        if (ms == 0 || style == HeroTransition.NONE) {
            EnterTransition.None togetherWith ExitTransition.None
        } else {
            val ease = tween<Float>(ms, easing = FastOutSlowInEasing)
            when (style) {
                HeroTransition.SLIDE -> (slideInHorizontally(tween(ms, easing = FastOutSlowInEasing)) { it / SLIDE_SHARE } + fadeIn(ease)) togetherWith
                    (slideOutHorizontally(tween(ms, easing = FastOutSlowInEasing)) { -it / SLIDE_SHARE } + fadeOut(ease))
                HeroTransition.ZOOM -> (scaleIn(ease, ZOOM_FROM) + fadeIn(ease)) togetherWith fadeOut(ease)
                else -> fadeIn(ease) togetherWith fadeOut(ease)
            }
        }
    }
}

/**
 * The slow motion of the logo from the `logo_animation` setting: rising and sinking, growing and shrinking, or
 * leaning, over a long cycle. Still when the setting is None or the animations are off.
 */
@Composable
fun Modifier.logoMotion(): Modifier {
    val settings = LocalZTheme.current.settings
    val style = settings.logoAnimation
    if (style == LogoAnimation.NONE || settings.animationSpeed == AnimationSpeed.OFF) return this
    val phase by rememberInfiniteTransition(label = "logo").animateFloat(
        0f, 1f, infiniteRepeatable(tween(LOGO_CYCLE_MS, easing = LinearEasing), RepeatMode.Restart), label = "logoPhase",
    )
    val rise = with(LocalDensity.current) { FLOAT_RISE.toPx() }
    return graphicsLayer {
        val wave = sin(phase * 2 * PI).toFloat()
        when (style) {
            LogoAnimation.FLOAT -> translationY = wave * rise
            LogoAnimation.BREATHE -> (1f + (wave + 1f) / 2f * BREATHE_GROWTH).let { scaleX = it; scaleY = it }
            LogoAnimation.SWAY -> rotationZ = wave * SWAY_DEGREES
            LogoAnimation.NONE -> Unit
        }
    }
}
