package dev.zlauncher.input

import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.sign

/**
 * Turns the lean of the right stick into a scrolling speed: nothing inside [deadZone], then from zero to [maxDpPerS]
 * along a curve with exponent [curve] (a light push reads slowly, a full one runs). Pure: time is passed in.
 */
class StickScroller(private val deadZone: Float, private val maxDpPerS: Float, private val curve: Float) {
    /** The speed in dp per second for an axis at [lean] (-1 to 1); negative scrolls up. */
    fun speed(lean: Float): Float {
        val size = abs(lean).coerceAtMost(1f)
        if (size <= deadZone) return 0f
        val share = (size - deadZone) / (1f - deadZone)
        return sign(lean) * maxDpPerS * share.pow(curve)
    }

    /** How far, in dp, an axis at [lean] scrolls in [elapsedMs]. */
    fun step(lean: Float, elapsedMs: Long): Float = speed(lean) * elapsedMs / MS_PER_S

    private companion object {
        /** Milliseconds in a second. */
        const val MS_PER_S = 1000f
    }
}
