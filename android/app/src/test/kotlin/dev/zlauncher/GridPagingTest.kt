package dev.zlauncher

import dev.zlauncher.ui.home.centringDistance
import dev.zlauncher.ui.home.fillerCount
import dev.zlauncher.ui.home.jumpTarget
import dev.zlauncher.ui.home.pageCount
import dev.zlauncher.ui.home.pageOf
import dev.zlauncher.ui.home.pageScrollDistance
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

    @Test
    fun scrollDistanceToTheNextPage() {
        // 5 columns, 3 rows of 200 px: from page 0 (cell 0) to page 1 (cell 15) is 3 rows.
        assertEquals(600f, pageScrollDistance(0, 0, 15, 5, 200), 0f)
        // Already scrolled 50 px into the row: 50 px less.
        assertEquals(550f, pageScrollDistance(0, 50, 15, 5, 200), 0f)
        // Back from page 1 to page 0.
        assertEquals(-600f, pageScrollDistance(15, 0, 0, 5, 200), 0f)
        assertEquals(0f, pageScrollDistance(15, 0, 17, 5, 200), 0f)
    }

    /** L2 and R2 jump a whole page in the same column, stop at the first and last cell, and go nowhere from the ends. */
    @Test
    fun shouldersJumpAPageInTheSameColumn() {
        // 5 columns, 3 rows a page: R2 from cell 7 lands on cell 22, L2 brings it back.
        assertEquals(22, jumpTarget(7, 40, 5, 3, forward = true))
        assertEquals(7, jumpTarget(22, 40, 5, 3, forward = false))
        // Past the last cell: the last cell; before the first: the first.
        assertEquals(39, jumpTarget(30, 40, 5, 3, forward = true))
        assertEquals(0, jumpTarget(4, 40, 5, 3, forward = false))
        assertNull(jumpTarget(39, 40, 5, 3, forward = true))
        assertNull(jumpTarget(0, 40, 5, 3, forward = false))
        // Nothing focused, or no layout yet.
        assertNull(jumpTarget(-1, 40, 5, 3, forward = true))
        assertNull(jumpTarget(3, 40, 5, 0, forward = true))
    }

    @Test
    fun theFocusedCellGoesToTheMiddle() {
        // A 100 px cell at 500 px in a 600 px viewport: 250 px of scroll leaves 250 px above and below it.
        assertEquals(250f, centringDistance(500f, 100f, 600f), 0f)
        // Above the middle the grid scrolls back.
        assertEquals(-150f, centringDistance(100f, 100f, 600f), 0f)
        // Already in the middle: no scroll.
        assertEquals(0f, centringDistance(250f, 100f, 600f), 0f)
    }
}
