package dev.zlauncher

import androidx.compose.ui.unit.dp
import dev.zlauncher.ui.menus.fittedRowHeight
import org.junit.Assert.assertEquals
import org.junit.Test

/** How the menu rows shrink to fit a short screen. */
class MenuFitTest {
    /** Rows that already fit keep the height asked for. */
    @Test
    fun roomyScreenKeepsRows() {
        assertEquals(73.dp, fittedRowHeight(5, 73.dp, 600.dp))
    }

    /** Seven Start menu rows on the bottom screen of the AYN Thor (about 468 dp) shrink so the last one is whole. */
    @Test
    fun shortScreenShrinksRows() {
        val row = fittedRowHeight(7, 73.dp, 450.dp)
        assertEquals(true, row < 73.dp && row * 7 + 1.5.dp * 6 <= 450.dp)
    }

    /** Rows never shrink below the minimum: past it the panel scrolls. */
    @Test
    fun rowsStopAtTheMinimum() {
        assertEquals(44.dp, fittedRowHeight(30, 73.dp, 300.dp))
    }

    /** A row asked smaller than the minimum is left alone. */
    @Test
    fun smallRowsAreNotGrown() {
        assertEquals(40.dp, fittedRowHeight(30, 40.dp, 300.dp))
    }
}
