package dev.zlauncher.input

import android.view.KeyEvent
import kotlin.math.abs

/** What the stick did to the D-pad it stands for. */
sealed interface StickStep {
    /**
     * A direction was pressed (or changed to) at this time: send the key down.
     *
     * @property keyCode the D-pad key.
     */
    data class Press(val keyCode: Int) : StickStep

    /**
     * The held direction repeats: send the key down again as a repeat.
     *
     * @property keyCode the D-pad key.
     * @property count the number of the repeat, from 1.
     */
    data class Repeat(val keyCode: Int, val count: Int) : StickStep

    /**
     * The held direction was let go: send the key up.
     *
     * @property keyCode the D-pad key.
     */
    data class Release(val keyCode: Int) : StickStep
}

/**
 * Turns the left stick into D-pad presses with the feel of a held D-pad: a press when an axis leans past [press], a
 * first repeat after [delayMs], then one every [rateMs], a release when the axis comes back under [release] (lower
 * than [press] so a stick hovering at the edge does not flicker). One direction is held at a time, the one the stick
 * leans on most. Pure: time is passed in, nothing is sent from here.
 */
class StickRepeater(
    private val press: Float,
    private val release: Float,
    private val delayMs: Long,
    private val rateMs: Long,
) {
    /** The D-pad key held now, or `null`. */
    var held: Int? = null
        private set

    /** When the next repeat is due. */
    private var nextAt = 0L

    /** How many repeats were sent for the held direction. */
    private var repeats = 0

    /** The stick moved to ([x], [y]) at [now] (ms): the steps this causes, in order. */
    fun onAxes(x: Float, y: Float, now: Long): List<StickStep> {
        val wanted = direction(x, y)
        val current = held
        if (current == wanted) return emptyList()
        val steps = ArrayList<StickStep>(2)
        if (current != null) steps += StickStep.Release(current)
        held = wanted
        if (wanted != null) {
            steps += StickStep.Press(wanted)
            nextAt = now + delayMs
            repeats = 0
        }
        return steps
    }

    /** Time passed to [now] (ms): the repeat that is due, if the stick is still held. */
    fun onTick(now: Long): StickStep? {
        val current = held
        if (current == null || now < nextAt) return null
        repeats++
        nextAt = now + rateMs
        return StickStep.Repeat(current, repeats)
    }

    /** The stick was let go or the window lost the focus: the steps that release what is held. */
    fun reset(): List<StickStep> = onAxes(0f, 0f, 0L)

    /** The D-pad key the stick stands for, keeping the held one while it stays above the release threshold. */
    private fun direction(x: Float, y: Float): Int? {
        val horizontal = abs(x) >= abs(y)
        val lean = if (horizontal) abs(x) else abs(y)
        val candidate = when {
            lean < press -> null
            horizontal -> if (x < 0) KeyEvent.KEYCODE_DPAD_LEFT else KeyEvent.KEYCODE_DPAD_RIGHT
            else -> if (y < 0) KeyEvent.KEYCODE_DPAD_UP else KeyEvent.KEYCODE_DPAD_DOWN
        }
        val current = held
        return if (candidate == null && current != null && leanAlong(current, x, y) >= release) current else candidate
    }

    /** How far the stick leans along the direction of [keyCode] (negative when it leans the other way). */
    private fun leanAlong(keyCode: Int, x: Float, y: Float): Float = when (keyCode) {
        KeyEvent.KEYCODE_DPAD_LEFT -> -x
        KeyEvent.KEYCODE_DPAD_RIGHT -> x
        KeyEvent.KEYCODE_DPAD_UP -> -y
        else -> y
    }
}
