package dev.zlauncher

import dev.zlauncher.audio.bufferMs
import org.junit.Assert.assertEquals
import org.junit.Test

/** The estimate of the audio path's buffering used by the debug latency line (RF-51). */
class SoundLatencyTest {
    /** Two buffers of 240 frames at 48 kHz are 10 ms; a larger buffer costs proportionally more. */
    @Test
    fun bufferingIsTwoBuffersOfTheOutput() {
        assertEquals(10.0, bufferMs(240, 48_000), 1e-9)
        assertEquals(21.333, bufferMs(512, 48_000), 1e-3)
        assertEquals(bufferMs(256, 44_100) * 2, bufferMs(512, 44_100), 1e-9)
    }
}
