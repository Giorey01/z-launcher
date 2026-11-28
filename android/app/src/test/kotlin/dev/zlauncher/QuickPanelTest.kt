package dev.zlauncher

import dev.zlauncher.nav.QUICK_BRIGHTNESS
import dev.zlauncher.nav.QUICK_FIRST_ENTRY
import dev.zlauncher.nav.QUICK_TOGGLES
import dev.zlauncher.nav.QUICK_VOLUME
import dev.zlauncher.nav.QuickDir
import dev.zlauncher.nav.quickMove
import dev.zlauncher.status.AgeUnit
import dev.zlauncher.status.ageOf
import org.junit.Assert.assertEquals
import org.junit.Test

/** The focus order and the notification ages of the quick panel (RF-68). */
class QuickPanelTest {
    /** The toggles are a row: Left and Right stop at the ends. */
    @Test
    fun toggleRowStopsAtTheEnds() {
        assertEquals(0, quickMove(0, QuickDir.LEFT, 3, 0))
        assertEquals(1, quickMove(0, QuickDir.RIGHT, 3, 0))
        assertEquals(QUICK_TOGGLES - 1, quickMove(QUICK_TOGGLES - 1, QuickDir.RIGHT, 3, 0))
    }

    /** Down leaves the row for brightness; Up from it goes back to the toggle that was left. */
    @Test
    fun downAndBackUpKeepsTheToggle() {
        assertEquals(QUICK_BRIGHTNESS, quickMove(3, QuickDir.DOWN, 0, 3))
        assertEquals(3, quickMove(QUICK_BRIGHTNESS, QuickDir.UP, 0, 3))
        assertEquals(QUICK_VOLUME, quickMove(QUICK_BRIGHTNESS, QuickDir.DOWN, 0, 3))
    }

    /** The column goes through the volume to the rows and stops on the last row, or on the volume when there are none. */
    @Test
    fun columnStopsOnTheLastRow() {
        assertEquals(QUICK_FIRST_ENTRY, quickMove(QUICK_VOLUME, QuickDir.DOWN, 2, 0))
        assertEquals(QUICK_FIRST_ENTRY + 1, quickMove(QUICK_FIRST_ENTRY, QuickDir.DOWN, 2, 0))
        assertEquals(QUICK_FIRST_ENTRY + 1, quickMove(QUICK_FIRST_ENTRY + 1, QuickDir.DOWN, 2, 0))
        assertEquals(QUICK_VOLUME, quickMove(QUICK_VOLUME, QuickDir.DOWN, 0, 0))
        assertEquals(QUICK_VOLUME, quickMove(QUICK_FIRST_ENTRY, QuickDir.UP, 2, 0))
    }

    /** Left and Right on a row or a slider do not move the focus (the slider adjusts instead). */
    @Test
    fun sideKeysDoNotLeaveTheColumn() {
        assertEquals(QUICK_BRIGHTNESS, quickMove(QUICK_BRIGHTNESS, QuickDir.LEFT, 2, 0))
        assertEquals(QUICK_FIRST_ENTRY, quickMove(QUICK_FIRST_ENTRY, QuickDir.RIGHT, 2, 0))
    }

    /** The age is the largest whole unit: minutes, hours, days, then weeks. */
    @Test
    fun ageUsesTheLargestWholeUnit() {
        val minute = 60_000L
        assertEquals(AgeUnit.NOW, ageOf(30_000L, 0L).unit)
        assertEquals(6, ageOf(6 * minute + 5, 0L).value)
        assertEquals(AgeUnit.MINUTE, ageOf(59 * minute, 0L).unit)
        assertEquals(AgeUnit.HOUR, ageOf(60 * minute, 0L).unit)
        assertEquals(AgeUnit.DAY, ageOf(24 * 60 * minute, 0L).unit)
        val weeks = ageOf(15 * 24 * 60 * minute, 0L)
        assertEquals(AgeUnit.WEEK, weeks.unit)
        assertEquals(2, weeks.value)
    }

    /** A notification posted in the future (clock change) is "now", not a negative age. */
    @Test
    fun futureAgeIsNow() {
        assertEquals(AgeUnit.NOW, ageOf(0L, 10_000_000L).unit)
    }
}
