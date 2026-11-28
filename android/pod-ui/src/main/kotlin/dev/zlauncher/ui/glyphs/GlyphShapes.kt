package dev.zlauncher.ui.glyphs

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp

/** Share of the drawing's side the line of a shape is thick. */
private const val LINE = 0.11f

/** Share of the drawing's side the shapes stay away from its edge. */
private const val MARGIN = 0.14f

/** Height of the equilateral triangle against its side. */
private const val TRIANGLE_HEIGHT = 0.866f

/** Where the first line of the menu glyph sits, as a share of the height. */
private const val MENU_FIRST_LINE = 0.15f

/** Gap between the lines of the menu glyph, as a share of the height. */
private const val MENU_LINE_GAP = 0.35f

/** Draws [shape] in [color] in a square of [size]: lines only, our own drawing. */
@Composable
fun GlyphShapeIcon(shape: GlyphShape, color: Color, size: Dp, modifier: Modifier = Modifier) {
    Canvas(modifier.size(size)) { drawGlyphShape(shape, color) }
}

/** Draws the shape over the whole canvas. */
private fun DrawScope.drawGlyphShape(shape: GlyphShape, color: Color) {
    val line = Stroke(this.size.minDimension * LINE, cap = StrokeCap.Round)
    val m = this.size.minDimension * MARGIN
    val box = Size(this.size.width - 2 * m, this.size.height - 2 * m)
    when (shape) {
        GlyphShape.CROSS -> cross(color, line, m, box, diagonal = true)
        GlyphShape.PLUS -> cross(color, line, m, box, diagonal = false)
        GlyphShape.CIRCLE -> drawCircle(color, box.minDimension / 2, style = line)
        GlyphShape.SQUARE -> drawRect(color, Offset(m, m), box, style = line)
        GlyphShape.TRIANGLE -> triangle(color, line, m, box)
        GlyphShape.MENU -> menu(color, line, m, box)
    }
}

/** Two crossing lines: diagonal for the PlayStation cross, straight for the plus. */
private fun DrawScope.cross(color: Color, line: Stroke, m: Float, box: Size, diagonal: Boolean) {
    val a = Offset(m, m)
    val d = Offset(m + box.width, m + box.height)
    if (diagonal) {
        drawLine(color, a, d, line.width, line.cap)
        drawLine(color, Offset(d.x, a.y), Offset(a.x, d.y), line.width, line.cap)
    } else {
        val c = Offset(m + box.width / 2, m + box.height / 2)
        drawLine(color, Offset(a.x, c.y), Offset(d.x, c.y), line.width, line.cap)
        drawLine(color, Offset(c.x, a.y), Offset(c.x, d.y), line.width, line.cap)
    }
}

/** An outlined triangle pointing up, centred in the box. */
private fun DrawScope.triangle(color: Color, line: Stroke, m: Float, box: Size) {
    val side = box.width
    val height = side * TRIANGLE_HEIGHT
    val top = m + (box.height - height) / 2
    val path = Path().apply {
        moveTo(m + side / 2, top)
        lineTo(m + side, top + height)
        lineTo(m, top + height)
        close()
    }
    drawPath(path, color, style = Stroke(line.width, cap = line.cap, join = StrokeJoin.Round))
}

/** Three horizontal lines. */
private fun DrawScope.menu(color: Color, line: Stroke, m: Float, box: Size) {
    for (i in 0..2) {
        val y = m + box.height * (MENU_FIRST_LINE + MENU_LINE_GAP * i)
        drawLine(color, Offset(m, y), Offset(m + box.width, y), line.width, line.cap)
    }
}
