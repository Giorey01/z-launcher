package dev.zlauncher.ui.glyphs

import androidx.compose.runtime.compositionLocalOf

/**
 * A button of the controller as the launcher names it: by the position Android reports, where [A] is the bottom
 * face button, [B] the right one, [X] the left one and [Y] the top one, whatever is printed on the pad.
 */
enum class PadKey {
    /** Bottom face button: confirm. */
    A,

    /** Right face button: back. */
    B,

    /** Left face button. */
    X,

    /** Top face button. */
    Y,

    /** Left bumper. */
    LB,

    /** Right bumper. */
    RB,

    /** Left trigger. */
    LT,

    /** Start (the menu button). */
    START,
}

/** The family of a controller's face buttons: what is printed on them. */
enum class GlyphFamily {
    /** Letters A B X Y, A at the bottom. */
    XBOX,

    /** Cross, circle, square and triangle. */
    PLAYSTATION,

    /** Letters A B X Y with A and B (and X and Y) swapped in position against Xbox. */
    NINTENDO,
}

/** The shapes the launcher draws itself, as vector paths: no brand artwork is used. */
enum class GlyphShape {
    /** PlayStation bottom button. */
    CROSS,

    /** PlayStation right button. */
    CIRCLE,

    /** PlayStation left button. */
    SQUARE,

    /** PlayStation top button. */
    TRIANGLE,

    /** Three horizontal lines: the Start or Options button. */
    MENU,

    /** A plus sign: the Start button of a Nintendo pad. */
    PLUS,
}

/**
 * What a hint shows for a button: a short text or a drawn shape.
 */
sealed interface Glyph {
    /**
     * A short text ("A", "LB").
     *
     * @property text the text.
     */
    data class Label(val text: String) : Glyph

    /**
     * A shape drawn by the launcher.
     *
     * @property shape which shape.
     */
    data class Shape(val shape: GlyphShape) : Glyph
}

/**
 * How the hints are drawn now: the [family] whose buttons are shown and, for a Nintendo layout, whether confirm
 * follows the label ([confirmByLabel]: the key events A and B, and X and Y, are swapped before the launcher reads
 * them, so the button printed A confirms) or the position (the bottom button confirms, as on every other pad).
 */
data class GlyphStyle(val family: GlyphFamily = GlyphFamily.XBOX, val confirmByLabel: Boolean = false) {
    /** Whether the key events must be swapped (A with B, X with Y) before they are read. */
    val swapsKeys: Boolean get() = family == GlyphFamily.NINTENDO && confirmByLabel

    /** What the hint of [key] shows in this style. */
    fun glyph(key: PadKey): Glyph = when (family) {
        GlyphFamily.XBOX -> xbox(key)
        GlyphFamily.PLAYSTATION -> playstation(key)
        GlyphFamily.NINTENDO -> nintendo(key)
    }

    /** The text of [key] for a sentence ("Press A"): a symbol's name when it is a shape. */
    fun name(key: PadKey): String = when (val g = glyph(key)) {
        is Glyph.Label -> g.text
        is Glyph.Shape -> g.shape.name.lowercase()
    }

    /** Xbox: the letters, in the positions Android reports. */
    private fun xbox(key: PadKey): Glyph = when (key) {
        PadKey.A -> Glyph.Label("A")
        PadKey.B -> Glyph.Label("B")
        PadKey.X -> Glyph.Label("X")
        PadKey.Y -> Glyph.Label("Y")
        PadKey.LB -> Glyph.Label("LB")
        PadKey.RB -> Glyph.Label("RB")
        PadKey.LT -> Glyph.Label("LT")
        PadKey.START -> Glyph.Shape(GlyphShape.MENU)
    }

    /** PlayStation: shapes for the face buttons, L1, R1, L2. */
    private fun playstation(key: PadKey): Glyph = when (key) {
        PadKey.A -> Glyph.Shape(GlyphShape.CROSS)
        PadKey.B -> Glyph.Shape(GlyphShape.CIRCLE)
        PadKey.X -> Glyph.Shape(GlyphShape.SQUARE)
        PadKey.Y -> Glyph.Shape(GlyphShape.TRIANGLE)
        PadKey.LB -> Glyph.Label("L1")
        PadKey.RB -> Glyph.Label("R1")
        PadKey.LT -> Glyph.Label("L2")
        PadKey.START -> Glyph.Shape(GlyphShape.MENU)
    }

    /**
     * Nintendo: by position the bottom button is printed B and the right one A (same for Y and X); with
     * [confirmByLabel] the events are swapped, so the logical A is the button printed A.
     */
    private fun nintendo(key: PadKey): Glyph = when (key) {
        PadKey.A -> Glyph.Label(if (confirmByLabel) "A" else "B")
        PadKey.B -> Glyph.Label(if (confirmByLabel) "B" else "A")
        PadKey.X -> Glyph.Label(if (confirmByLabel) "X" else "Y")
        PadKey.Y -> Glyph.Label(if (confirmByLabel) "Y" else "X")
        PadKey.LB -> Glyph.Label("L")
        PadKey.RB -> Glyph.Label("R")
        PadKey.LT -> Glyph.Label("ZL")
        PadKey.START -> Glyph.Shape(GlyphShape.PLUS)
    }

    /** The shared default: Xbox, which is also what the built-in pad of the AYN Thor is. */
    companion object {
        /** Xbox letters, confirm by position. */
        val Default = GlyphStyle()
    }
}

/** The style every hint reads; the window sets it from the setting and the controller in use. */
val LocalGlyphStyle = compositionLocalOf { GlyphStyle.Default }
