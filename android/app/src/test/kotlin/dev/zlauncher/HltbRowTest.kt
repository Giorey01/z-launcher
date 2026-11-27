package dev.zlauncher

import dev.zlauncher.core.nativecore.HltbTimes
import dev.zlauncher.ui.info.HltbTime
import dev.zlauncher.ui.info.formatHours
import dev.zlauncher.ui.info.hltbTimesOf
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The pure parts of the HowLongToBeat row of the game sheet. */
class HltbRowTest {
    /** The three times, in order, with the string of each. */
    @Test
    fun allThreeTimesShowInOrder() {
        val times = HltbTimes(hltbId = 7, mainHours = 10.0, extraHours = 15.5, completeHours = 40.0)
        assertEquals(
            listOf(
                HltbTime(R.string.info_hltb_main, 10.0),
                HltbTime(R.string.info_hltb_extra, 15.5),
                HltbTime(R.string.info_hltb_complete, 40.0),
            ),
            hltbTimesOf(times),
        )
    }

    /** A time the site lacks is left out, and a game with none shows nothing. */
    @Test
    fun missingTimesAreLeftOut() {
        val some = HltbTimes(hltbId = 7, mainHours = null, extraHours = 15.5, completeHours = null)
        assertEquals(listOf(HltbTime(R.string.info_hltb_extra, 15.5)), hltbTimesOf(some))
        val none = HltbTimes(hltbId = 7, mainHours = null, extraHours = null, completeHours = null)
        assertTrue(hltbTimesOf(none).isEmpty())
    }

    /** Whole hours have no decimals and half hours use the locale's separator. */
    @Test
    fun hoursFollowTheLocale() {
        assertEquals("20", formatHours(20.0, Locale.ENGLISH))
        assertEquals("20.5", formatHours(20.5, Locale.ENGLISH))
        assertEquals("20,5", formatHours(20.5, Locale.ITALIAN))
        assertEquals("0.5", formatHours(0.5, Locale.ENGLISH))
    }
}
