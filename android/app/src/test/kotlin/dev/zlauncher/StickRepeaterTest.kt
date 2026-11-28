package dev.zlauncher

import android.view.KeyEvent
import dev.zlauncher.input.StickRepeater
import dev.zlauncher.input.StickStep
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The left stick as a D-pad: dead zone, hysteresis, and the repeat timing of a held key. */
class StickRepeaterTest {
    /** A repeater with press 0.5, release 0.3, first repeat after 500 ms, then every 50 ms. */
    private fun repeater() = StickRepeater(0.5f, 0.3f, 500, 50)

    /** A stick inside the dead zone does nothing. */
    @Test
    fun deadZoneIsIgnored() {
        val r = repeater()
        assertEquals(emptyList<StickStep>(), r.onAxes(0.49f, 0.1f, 0))
        assertNull(r.held)
    }

    /** Leaning past the threshold presses once; the repeats start after the delay, then at the rate. */
    @Test
    fun pressThenDelayedRepeats() {
        val r = repeater()
        assertEquals(listOf<StickStep>(StickStep.Press(KeyEvent.KEYCODE_DPAD_RIGHT)), r.onAxes(0.9f, 0f, 1000))
        assertNull(r.onTick(1499))
        assertEquals(StickStep.Repeat(KeyEvent.KEYCODE_DPAD_RIGHT, 1), r.onTick(1500))
        assertNull(r.onTick(1549))
        assertEquals(StickStep.Repeat(KeyEvent.KEYCODE_DPAD_RIGHT, 2), r.onTick(1550))
    }

    /** Between the release and the press thresholds a held direction stays; under the release it lets go. */
    @Test
    fun hysteresisKeepsTheDirection() {
        val r = repeater()
        r.onAxes(0f, 0.9f, 0)
        assertEquals(emptyList<StickStep>(), r.onAxes(0f, 0.4f, 10))
        assertEquals(KeyEvent.KEYCODE_DPAD_DOWN, r.held)
        assertEquals(listOf<StickStep>(StickStep.Release(KeyEvent.KEYCODE_DPAD_DOWN)), r.onAxes(0f, 0.2f, 20))
        assertNull(r.onTick(10_000))
    }

    /** Swinging to the other axis releases the old key and presses the new one. */
    @Test
    fun changingDirectionReleasesFirst() {
        val r = repeater()
        r.onAxes(-0.9f, 0f, 0)
        assertEquals(
            listOf(StickStep.Release(KeyEvent.KEYCODE_DPAD_LEFT), StickStep.Press(KeyEvent.KEYCODE_DPAD_UP)),
            r.onAxes(0f, -0.9f, 5),
        )
    }

    /** A new press restarts the delay; a release in between never repeats. */
    @Test
    fun repeatNeedsTheStickHeld() {
        val r = repeater()
        r.onAxes(0.9f, 0f, 0)
        r.onAxes(0f, 0f, 100)
        assertNull(r.onTick(600))
        r.onAxes(0.9f, 0f, 700)
        assertNull(r.onTick(1100))
        assertEquals(StickStep.Repeat(KeyEvent.KEYCODE_DPAD_RIGHT, 1), r.onTick(1200))
    }
}
