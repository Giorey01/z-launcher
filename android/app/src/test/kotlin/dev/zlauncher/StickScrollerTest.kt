package dev.zlauncher

import dev.zlauncher.core.nativecore.stickTuning
import dev.zlauncher.input.StickScroller
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The right stick's scrolling speed (RF-35), with the tuning of the core. */
class StickScrollerTest {
    /** The scroller with the core's values. */
    private val tuning = stickTuning()
    private val scroller = StickScroller(tuning.scrollDeadZone, tuning.scrollMaxDpPerS, tuning.scrollCurve)

    /** A resting or drifting stick does not scroll; past the edge the speed is the top one, signed by the side. */
    @Test
    fun deadZoneAndTopSpeed() {
        assertEquals(0f, scroller.speed(0f))
        assertEquals(0f, scroller.speed(tuning.scrollDeadZone))
        assertEquals(0f, scroller.speed(-tuning.scrollDeadZone / 2))
        assertEquals(tuning.scrollMaxDpPerS, scroller.speed(1f), 0.01f)
        assertEquals(-tuning.scrollMaxDpPerS, scroller.speed(-1.4f), 0.01f)
    }

    /** The curve keeps a half push well under half the top speed, and the speed grows with the lean. */
    @Test
    fun lightPushReadsSlowly() {
        val half = scroller.speed(0.6f)
        assertTrue(half > 0f && half < tuning.scrollMaxDpPerS / 2)
        assertTrue(scroller.speed(0.8f) > half)
    }

    /** A step is the speed over the time passed: a full push for a second scrolls the top speed. */
    @Test
    fun stepIsSpeedTimesTime() {
        assertEquals(tuning.scrollMaxDpPerS, scroller.step(1f, 1000), 0.01f)
        assertEquals(0f, scroller.step(1f, 0))
        assertEquals(scroller.speed(0.7f) * 0.016f, scroller.step(0.7f, 16), 0.001f)
    }
}
