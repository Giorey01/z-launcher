package dev.zlauncher

import dev.zlauncher.core.nativecore.HltbTimes
import dev.zlauncher.ui.hero.HltbCache
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The memory of the hero's HowLongToBeat badges, which keeps a fast focus from flickering. */
class HeroHltbCacheTest {
    private fun times(main: Double) = HltbTimes(hltbId = 1, mainHours = main, extraHours = null, completeHours = null)

    /** A remembered game answers at once; an unknown one answers nothing (never another game's times). */
    @Test
    fun remembersPerGame() {
        val cache = HltbCache(4)
        cache[1] = times(10.0)
        assertEquals(times(10.0), cache[1])
        assertNull(cache[2])
        assertFalse(2L in cache)
    }

    /** A game with no data is remembered as such, apart from one never read. */
    @Test
    fun remembersAbsence() {
        val cache = HltbCache(4)
        cache[3] = null
        assertTrue(3L in cache)
        assertNull(cache[3])
    }

    /** Past its capacity the least recently used game goes first. */
    @Test
    fun dropsTheLeastRecentlyUsed() {
        val cache = HltbCache(2)
        cache[1] = times(1.0)
        cache[2] = times(2.0)
        cache[1]
        cache[3] = times(3.0)
        assertTrue(1L in cache)
        assertFalse(2L in cache)
        assertTrue(3L in cache)
    }
}
