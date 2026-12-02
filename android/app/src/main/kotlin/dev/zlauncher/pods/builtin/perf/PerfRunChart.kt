package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.ui.theme.LocalZTheme

/** Height of a chart of a saved recording. */
private val CHART_HEIGHT = 96.dp

/** Thickness of the line of a chart. */
private val LINE_WIDTH = 1.5.dp

/** Thickness of the baseline. */
private val BASE_WIDTH = 1.dp

/** Radius of the dot that marks a point with stutters. */
private val DOT_RADIUS = 3.dp

/** Opacity of the band behind a point with stutters. */
private const val BAND_ALPHA = 0.3f

/**
 * A chart of one value of a saved recording over time (RF-92): the line, with a gap where a point has no value, and the points
 * that had stutters marked by a band and a dot. [data] says the values and the top of the scale; the scale is written at the
 * top right. It draws once: the data of a saved run does not change.
 */
@Composable
fun PerfRunChart(data: RunChartData, scaleLabel: String, modifier: Modifier = Modifier, height: Dp = CHART_HEIGHT) {
    val theme = LocalZTheme.current
    Box(modifier.fillMaxWidth()) {
        Canvas(Modifier.fillMaxWidth().height(height)) {
            drawRunChart(data, theme.accentStart, theme.textPrimary, theme.accentStart.copy(alpha = BAND_ALPHA), theme.divider)
        }
        Text(scaleLabel, Modifier.align(Alignment.TopEnd), color = theme.textSecondary, fontSize = 11.sp)
    }
}

/** Draws [data]: the bands of the points with stutters in [band], the baseline in [base], the line in [line] and the dots in [dot]. */
private fun DrawScope.drawRunChart(data: RunChartData, line: Color, dot: Color, band: Color, base: Color) {
    val width = size.width
    val height = size.height
    val count = data.values.size
    val step = if (count > 1) width / (count - 1) else 0f
    val bandWidth = maxOf(step, DOT_RADIUS.toPx())
    for (i in 0 until count) {
        if (data.hitches[i]) drawLine(band, Offset(i * step, height), Offset(i * step, 0f), bandWidth)
    }
    drawLine(base, Offset(0f, height), Offset(width, height), BASE_WIDTH.toPx())
    val path = Path()
    var pen = false
    for (i in 0 until count) {
        val value = data.values[i]
        if (value == null) {
            pen = false
        } else {
            val y = height - (value / data.ceiling).coerceIn(0f, 1f) * height
            if (pen) path.lineTo(i * step, y) else path.moveTo(i * step, y)
            pen = true
            if (data.hitches[i]) drawCircle(dot, DOT_RADIUS.toPx(), Offset(i * step, y))
        }
    }
    drawPath(path, line, style = Stroke(width = LINE_WIDTH.toPx()))
}
