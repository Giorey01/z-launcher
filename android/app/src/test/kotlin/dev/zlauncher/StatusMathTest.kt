package dev.zlauncher

import dev.zlauncher.status.MAX_SYSTEM_BRIGHTNESS
import dev.zlauncher.status.MIN_SYSTEM_BRIGHTNESS
import dev.zlauncher.status.NotificationRow
import dev.zlauncher.status.brightnessFractionOf
import dev.zlauncher.status.stepFraction
import dev.zlauncher.status.stepLevel
import dev.zlauncher.status.systemBrightnessOf
import dev.zlauncher.status.visibleRows
import dev.zlauncher.status.windowBrightnessOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The arithmetic and the list choice behind the status panel (RF-68). */
class StatusMathTest {
    /** A notification row with the fields the tests care about. */
    private fun row(key: String, at: Long, title: String = "t", summary: Boolean = false) =
        NotificationRow(key, "app", title, "", dismissible = true, openable = true, groupSummary = summary, postedAt = at)

    /** A volume step moves one level and stops at both ends. */
    @Test
    fun volumeStopsAtTheEnds() {
        assertEquals(8, stepLevel(7, 1, 15))
        assertEquals(15, stepLevel(15, 1, 15))
        assertEquals(0, stepLevel(0, -1, 15))
    }

    /** A device without a volume range never goes below zero. */
    @Test
    fun volumeWithNoRangeStaysAtZero() {
        assertEquals(0, stepLevel(0, 1, 0))
    }

    /** A brightness step is a tenth, also from a value between steps. */
    @Test
    fun brightnessMovesInTenths() {
        assertEquals(0.6f, stepFraction(0.5f, 1), 0.001f)
        assertEquals(0.6f, stepFraction(0.46f, 1), 0.001f)
        assertEquals(1f, stepFraction(1f, 1), 0f)
        assertEquals(0f, stepFraction(0f, -1), 0f)
    }

    /** The system value never reaches a dark screen and the fraction goes back to what was written. */
    @Test
    fun systemBrightnessRoundTrips() {
        assertEquals(MIN_SYSTEM_BRIGHTNESS, systemBrightnessOf(0f))
        assertEquals(MAX_SYSTEM_BRIGHTNESS, systemBrightnessOf(1f))
        assertEquals(0.5f, brightnessFractionOf(systemBrightnessOf(0.5f)), 0.01f)
        assertEquals(0f, brightnessFractionOf(0), 0f)
    }

    /** The window brightness is never fully dark. */
    @Test
    fun windowBrightnessIsNeverBlack() {
        assertTrue(windowBrightnessOf(0f) > 0f)
        assertEquals(1f, windowBrightnessOf(3f), 0f)
    }

    /** Group summaries and empty notifications are not listed; the newest comes first. */
    @Test
    fun rowsAreFilteredAndNewestFirst() {
        val rows = listOf(row("old", 1), row("sum", 5, summary = true), row("empty", 6, title = ""), row("new", 9))
        assertEquals(listOf("new", "old"), visibleRows(rows).map { it.key })
    }
}
