package dev.zlauncher

import dev.zlauncher.core.nativecore.AnimationSpeed
import dev.zlauncher.ui.pad.durationShare
import org.junit.Assert.assertEquals
import org.junit.Test

/** The UI animation speed of the settings scales every motion of the interface. */
class MotionTest {
    /** Normal keeps the whole duration, Fast half of it, Off none: the change is then immediate. */
    @Test
    fun speedScalesTheDurations() {
        assertEquals(1f, durationShare(AnimationSpeed.NORMAL), 0f)
        assertEquals(0.5f, durationShare(AnimationSpeed.FAST), 0f)
        assertEquals(0f, durationShare(AnimationSpeed.OFF), 0f)
    }
}
