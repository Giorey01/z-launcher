package dev.zlauncher.ui.glyphs

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.sp

/** Share of the badge's side that a drawn shape fills. */
private const val SHAPE_SHARE = 0.62f

/** Share of the badge's side the font size of a label is, for a one-letter label. */
private const val LABEL_SHARE = 0.46f

/** Share a two-letter label shrinks to so that it still fits the circle. */
private const val LONG_LABEL_FACTOR = 0.82f

/**
 * The mark of [key] in the current [LocalGlyphStyle]: its letter or its drawn shape, in [color], inside a square of
 * [size] (the badge around it is the caller's).
 */
@Composable
fun GlyphMark(key: PadKey, color: Color, size: Dp, modifier: Modifier = Modifier, style: GlyphStyle = LocalGlyphStyle.current) {
    when (val glyph = style.glyph(key)) {
        is Glyph.Label -> {
            val factor = if (glyph.text.length > 1) LONG_LABEL_FACTOR else 1f
            Text(glyph.text, modifier, color = color, fontSize = (size.value * LABEL_SHARE * factor).sp, fontWeight = FontWeight.SemiBold)
        }
        is Glyph.Shape -> GlyphShapeIcon(glyph.shape, color, size * SHAPE_SHARE, modifier)
    }
}
