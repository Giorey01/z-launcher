package dev.zlauncher

import dev.zlauncher.ui.home.fillerCount
import dev.zlauncher.ui.home.pageCount
import dev.zlauncher.ui.home.pageOf
import dev.zlauncher.ui.home.pageStart
import dev.zlauncher.ui.home.pageStep
import dev.zlauncher.ui.home.rowsPerPage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The page arithmetic of the paged home grid. */
class GridPagingTest {
    @Test
    fun rowsThatFitTheViewport() {
        assertEquals(3, rowsPerPage(1000, 300))
        assertEquals(1, rowsPerPage(200, 300))
        assertEquals(0, rowsPerPage(1000, 0))
    }

    @Test
    fun pagesAreCountedByFullAndPartialPages() {
        assertEquals(1, pageCount(0, 5, 3))
        assertEquals(1, pageCount(15, 5, 3))
        assertEquals(2, pageCount(16, 5, 3))
        assertEquals(3, pageCount(31, 5, 3))
    }

    @Test
    fun cellsBelongToThePageOfTheirRow() {
        assertEquals(0, pageOf(14, 5, 3))
        assertEquals(1, pageOf(15, 5, 3))
        assertEquals(15, pageStart(1, 5, 3))
    }

    @Test
    fun lastPageIsPaddedToFullHeight() {
        assertEquals(14, fillerCount(16, 16, 5, 3))
        assertEquals(0, fillerCount(15, 15, 5, 3))
        assertEquals(0, fillerCount(40, 16, 5, 3))
    }

    @Test
    fun movingPastThePageEdgeTurnsThePage() {
        assertEquals(15, pageStep(10, 40, 5, 3, down = true))
        assertEquals(19, pageStep(14, 20, 5, 3, down = true))
        assertEquals(14, pageStep(19, 40, 5, 3, down = false))
    }

    @Test
    fun movingInsideAPageOrAtTheEndsDoesNotTurnIt() {
        assertNull(pageStep(0, 40, 5, 3, down = true))
        assertNull(pageStep(7, 40, 5, 3, down = false))
        assertNull(pageStep(2, 40, 5, 3, down = false))
        assertNull(pageStep(12, 15, 5, 3, down = true))
    }
}
