package dev.zlauncher

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.ButtonGlyphs
import dev.zlauncher.core.nativecore.glyphFamily
import dev.zlauncher.input.resolveGlyphStyle
import dev.zlauncher.input.swapFaceButtons
import dev.zlauncher.input.toPad
import dev.zlauncher.ui.glyphs.Glyph
import dev.zlauncher.ui.glyphs.GlyphFamily
import dev.zlauncher.ui.glyphs.GlyphShape
import dev.zlauncher.ui.glyphs.GlyphStyle
import dev.zlauncher.ui.glyphs.PadKey
import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The glyphs of the hints: which family a device gets (shared fixture, through the real core) and what each shows. */
class ControllerGlyphTest {
    /** Every device of `fixtures/controllers/cases.json` gets the family the fixture says, through the FFI. */
    @Test
    fun deviceFamiliesComeFromTheSharedFixture() {
        val doc = JSONObject(File(checkNotNull(System.getProperty("zl.fixturesDir")), "controllers/cases.json").readText())
        val cases = doc.getJSONArray("cases")
        assertTrue(cases.length() > 0)
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i)
            val expected = GlyphFamily.valueOf(c.getString("family").uppercase())
            val found = glyphFamily(c.getLong("vendor").toUInt(), c.getLong("product").toUInt(), c.getString("name")).toPad()
            assertEquals(c.getString("name"), expected, found)
        }
    }

    /** PlayStation shows symbols and L1/R1, Xbox letters and LB/RB. */
    @Test
    fun faceButtonsPerFamily() {
        val ps = GlyphStyle(GlyphFamily.PLAYSTATION)
        assertEquals(Glyph.Shape(GlyphShape.CROSS), ps.glyph(PadKey.A))
        assertEquals(Glyph.Label("R1"), ps.glyph(PadKey.RB))
        val xbox = GlyphStyle(GlyphFamily.XBOX)
        assertEquals(Glyph.Label("A"), xbox.glyph(PadKey.A))
        assertEquals(Glyph.Label("LB"), xbox.glyph(PadKey.LB))
    }

    /** By position a Nintendo pad confirms with the bottom button, printed B; by label the A on the right does. */
    @Test
    fun nintendoPositionAgainstLabel() {
        val byPosition = GlyphStyle(GlyphFamily.NINTENDO, confirmByLabel = false)
        assertEquals(Glyph.Label("B"), byPosition.glyph(PadKey.A))
        assertEquals(Glyph.Label("A"), byPosition.glyph(PadKey.B))
        assertFalse(byPosition.swapsKeys)
        val byLabel = GlyphStyle(GlyphFamily.NINTENDO, confirmByLabel = true)
        assertEquals(Glyph.Label("A"), byLabel.glyph(PadKey.A))
        assertTrue(byLabel.swapsKeys)
        assertFalse("only a Nintendo layout swaps", GlyphStyle(GlyphFamily.XBOX, confirmByLabel = true).swapsKeys)
    }

    /** The swap exchanges A with B and X with Y and leaves the rest. */
    @Test
    fun swapExchangesFaceButtons() {
        assertEquals(KeyEvent.KEYCODE_BUTTON_B, swapFaceButtons(KeyEvent.KEYCODE_BUTTON_A))
        assertEquals(KeyEvent.KEYCODE_BUTTON_A, swapFaceButtons(KeyEvent.KEYCODE_BUTTON_B))
        assertEquals(KeyEvent.KEYCODE_BUTTON_X, swapFaceButtons(KeyEvent.KEYCODE_BUTTON_Y))
        assertEquals(KeyEvent.KEYCODE_BUTTON_START, swapFaceButtons(KeyEvent.KEYCODE_BUTTON_START))
    }

    /** Automatic follows the controller; a picked family wins over it. */
    @Test
    fun settingOverridesDetection() {
        assertEquals(GlyphFamily.PLAYSTATION, resolveGlyphStyle(ButtonGlyphs.AUTOMATIC, GlyphFamily.PLAYSTATION).family)
        assertEquals(GlyphFamily.NINTENDO, resolveGlyphStyle(ButtonGlyphs.NINTENDO, GlyphFamily.PLAYSTATION).family)
        assertEquals(GlyphFamily.XBOX, resolveGlyphStyle(ButtonGlyphs.XBOX, GlyphFamily.NINTENDO).family)
        assertFalse(resolveGlyphStyle(ButtonGlyphs.AUTOMATIC, GlyphFamily.NINTENDO).swapsKeys)
        assertTrue(resolveGlyphStyle(ButtonGlyphs.NINTENDO_LABELS, GlyphFamily.XBOX).swapsKeys)
    }
}
