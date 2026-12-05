package dev.zlauncher

import dev.zlauncher.ui.settings.optionWindowStart
import org.junit.Assert.assertEquals
import org.junit.Test

/** Which options an open dropdown shows when it has more than fit in its card. */
class DropdownWindowTest {
    /** A short list shows everything from the first option. */
    @Test
    fun shortListStartsAtTheTop() {
        assertEquals(0, optionWindowStart(first = 0, highlighted = 3, total = 4, visible = 6))
    }

    /** The window stays put while the highlight moves inside it, and slides by one when it steps past the bottom. */
    @Test
    fun windowFollowsTheHighlightDown() {
        assertEquals(0, optionWindowStart(first = 0, highlighted = 5, total = 9, visible = 6))
        assertEquals(1, optionWindowStart(first = 0, highlighted = 6, total = 9, visible = 6))
        assertEquals(3, optionWindowStart(first = 1, highlighted = 8, total = 9, visible = 6))
    }

    /** Moving up past the top slides the window up; wrapping from the last option to the first goes back to the top. */
    @Test
    fun windowFollowsTheHighlightUpAndWraps() {
        assertEquals(2, optionWindowStart(first = 3, highlighted = 2, total = 9, visible = 6))
        assertEquals(0, optionWindowStart(first = 3, highlighted = 0, total = 9, visible = 6))
    }

    /** Opening on an option near the end shows it with the window ending at the last option, never past it. */
    @Test
    fun openingNearTheEndStaysInsideTheList() {
        assertEquals(3, optionWindowStart(first = 0, highlighted = 8, total = 9, visible = 6))
        assertEquals(3, optionWindowStart(first = 7, highlighted = 8, total = 9, visible = 6))
    }
}
