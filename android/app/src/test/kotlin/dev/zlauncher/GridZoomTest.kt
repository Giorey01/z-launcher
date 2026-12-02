package dev.zlauncher

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.gridZoomRange
import dev.zlauncher.ui.home.dualGridSpec
import dev.zlauncher.ui.home.pinchLevel
import dev.zlauncher.ui.home.previewScale
import dev.zlauncher.ui.home.steppedLevel
import dev.zlauncher.ui.home.usableOrder
import dev.zlauncher.ui.home.zoomDelta
import dev.zlauncher.ui.home.zoomRestoreTick
import java.io.File
import java.nio.file.Files
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The zoom of the Home grid (RF-23): the columns of each level, the level a pinch lands on and the order kept per
 * level, from the real Rust library and the fixture `fixtures/grid-zoom/grid_zoom.json` (the Rust tests of `zl-core`
 * read the same file).
 */
class GridZoomTest {
    /** The fixture document. */
    private val doc = JSONObject(File(checkNotNull(System.getProperty("zl.fixturesDir")), "grid-zoom/grid_zoom.json").readText())

    /** The strings of a JSON array. */
    private fun strings(array: JSONArray): List<String> = List(array.length()) { array.getString(it) }

    /** A pinch ends on the level the fixture says. */
    @Test
    fun pinchLandsOnTheFixtureLevel() {
        val cases = doc.getJSONArray("pinch")
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val got = pinchLevel(case.getInt("level"), case.getDouble("scale").toFloat())
            assertEquals(case.toString(), case.getInt("expect"), got)
        }
    }

    /** The saved order of a level comes back through the core, applied as the fixture says; levels do not mix. */
    @Test
    fun orderIsKeptPerLevel() {
        val core = Core(Files.createTempDirectory("zl-grid-zoom-test").resolve("data").toString())
        val cases = doc.getJSONArray("layout")
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val saved = strings(case.getJSONArray("saved"))
            val current = strings(case.getJSONArray("current"))
            core.setHomeLayout(2u, saved)
            assertEquals(saved, core.homeLayout(2u))
            assertEquals(case.toString(), strings(case.getJSONArray("expect")), core.arrangedHome(2u, current))
            assertEquals(current, core.arrangedHome(4u, current))
        }
    }

    /** The default level is the grid of before the zoom, farther levels have more columns, and the dual spec follows. */
    @Test
    fun levelsGiveTheirColumns() {
        val default = dualGridSpec(3)
        assertEquals(3, default.platformColumns)
        assertEquals(5, default.gameColumns)
        assertEquals(0, default.rows)
        assertTrue(dualGridSpec(1).platformColumns < dualGridSpec(5).platformColumns)
        assertTrue(dualGridSpec(1).gameColumns < dualGridSpec(5).gameColumns)
        assertEquals(dualGridSpec(5), dualGridSpec(99))
    }

    /** Button steps stop at the ends; R2 goes closer, L2 farther, other keys are not zoom keys. */
    @Test
    fun buttonsStepTheLevel() {
        assertEquals(4, steppedLevel(3, 1))
        assertEquals(1, steppedLevel(1, -1))
        assertEquals(5, steppedLevel(5, 1))
        assertEquals(-1, zoomDelta(KeyEvent.KEYCODE_BUTTON_R2))
        assertEquals(1, zoomDelta(KeyEvent.KEYCODE_BUTTON_L2))
        assertNull(zoomDelta(KeyEvent.KEYCODE_BUTTON_L1))
    }

    /** The preview of a pinch stays inside the range; an order that does not fit the items is not used; the tick moves with the level. */
    @Test
    fun previewOrderAndTick() {
        val range = gridZoomRange()
        assertEquals(range.previewMax, previewScale(10f, range), 0f)
        assertEquals(range.previewMin, previewScale(0.01f, range), 0f)
        assertEquals(1f, previewScale(1f, range), 0f)
        assertEquals(listOf("b", "a"), usableOrder(listOf("b", "a"), listOf("a", "b")))
        assertEquals(listOf("a", "b", "c"), usableOrder(listOf("b", "a"), listOf("a", "b", "c")))
        assertEquals(listOf("a", "b"), usableOrder(listOf("a", "x"), listOf("a", "b")))
        assertNotEquals(zoomRestoreTick(3, 2), zoomRestoreTick(3, 3))
        assertNotEquals(zoomRestoreTick(3, 2), zoomRestoreTick(4, 2))
    }
}
