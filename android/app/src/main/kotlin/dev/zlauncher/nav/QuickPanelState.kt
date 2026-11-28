package dev.zlauncher.nav

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue

/** Number of quick toggles in the top row of the quick panel (Wi-Fi, Bluetooth, Do Not Disturb, screens, settings). */
const val QUICK_TOGGLES = 5

/** Index of the brightness slider in the quick panel's focus order. */
const val QUICK_BRIGHTNESS = QUICK_TOGGLES

/** Index of the volume slider in the quick panel's focus order. */
const val QUICK_VOLUME = QUICK_TOGGLES + 1

/** Index of the first row of the list under the sliders (a permission row or a notification). */
const val QUICK_FIRST_ENTRY = QUICK_TOGGLES + 2

/** A direction of the D-pad inside the quick panel. */
enum class QuickDir {
    /** Up. */
    UP,

    /** Down. */
    DOWN,

    /** Left. */
    LEFT,

    /** Right. */
    RIGHT,
}

/**
 * The index the focus of the quick panel moves to from [index] in direction [dir]. The toggles (`0..4`) form a row;
 * the two sliders and the [entryCount] list rows form a column under it. Down from the row goes to the slider and Up
 * back to the toggle that was left ([lastToggle]). Left and Right on a slider or a row do not move (they adjust).
 */
fun quickMove(index: Int, dir: QuickDir, entryCount: Int, lastToggle: Int): Int {
    val last = maxOf(QUICK_FIRST_ENTRY + entryCount - 1, QUICK_VOLUME)
    return when {
        index < QUICK_TOGGLES -> when (dir) {
            QuickDir.LEFT -> (index - 1).coerceAtLeast(0)
            QuickDir.RIGHT -> (index + 1).coerceAtMost(QUICK_TOGGLES - 1)
            QuickDir.DOWN -> QUICK_BRIGHTNESS
            QuickDir.UP -> index
        }
        dir == QuickDir.UP -> if (index == QUICK_BRIGHTNESS) lastToggle.coerceIn(0, QUICK_TOGGLES - 1) else index - 1
        dir == QuickDir.DOWN -> (index + 1).coerceAtMost(last)
        else -> index
    }
}

/** What the quick panel on screen lets the keys do; the composable registers it while it is shown. */
interface QuickControls {
    /** How many list rows are under the sliders now. */
    val entryCount: Int

    /** A on the item at [index]: runs a toggle or opens a row. */
    fun activate(index: Int)

    /** Left (-1) or Right (+1) on the slider at [index]. */
    fun step(index: Int, delta: Int)

    /** X on the item at [index]: dismisses a notification. */
    fun dismiss(index: Int)
}

/**
 * The state of the quick panel (RF-68): which item the pad has focus on. The panel may be drawn on a window that
 * does not get the keys (the hero display forwards them to the grid's window), so the focus is this index and not
 * a Compose focus.
 */
class QuickPanelState {
    /** The item the pad is on: a toggle, a slider or a list row (see [QUICK_FIRST_ENTRY]). */
    var index by mutableIntStateOf(0)

    /** The toggle the focus was on before it went down to the sliders. */
    var lastToggle = 0
        private set

    /** The panel that is on screen, `null` when none. */
    var controls: QuickControls? = null

    /** Puts the focus on the first toggle, as the panel opens. */
    fun reset() {
        index = 0
        lastToggle = 0
    }

    /** Moves the focus; `true` when it moved. */
    fun move(dir: QuickDir): Boolean {
        val next = quickMove(index, dir, controls?.entryCount ?: 0, lastToggle)
        if (next == index) return false
        focus(next)
        return true
    }

    /** Puts the focus on [item] (a move or a touch), remembering the toggle it leaves. */
    fun focus(item: Int) {
        if (index < QUICK_TOGGLES) lastToggle = index
        index = item
    }
}
