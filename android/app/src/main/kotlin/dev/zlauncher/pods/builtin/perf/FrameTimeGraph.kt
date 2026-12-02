package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.PerfRecentFrames
import dev.zlauncher.ui.theme.LocalZTheme

/** The most frames the graph shows: the ring of the core (`RECENT_FRAMES` in `zl-config`) is never longer. A narrower ring leaves the left side empty. */
private const val MAX_COLUMNS = 300

/** Height of the graph unless the caller says another. */
private val DEFAULT_HEIGHT = 72.dp

/** Thickness of the line of the frame times. */
private val LINE_WIDTH = 1.5.dp

/** Thickness of the bar that marks a frame that stuttered. */
private val SPIKE_WIDTH = 2.dp

/** Thickness of the baseline and the reference line. */
private val GUIDE_WIDTH = 1.dp

/** Length of a dash of the reference line, and of the gap after it. */
private val DASH = 6.dp

/** Opacity of the reference line, so it reads as a guide and not as data. */
private const val GUIDE_ALPHA = 0.45f

/**
 * The graph of the latest frame times (the stutter graph): the line of each frame's time, newest on the right, a dashed
 * reference line at the refresh period of the display, and a bar on every frame that stuttered. The scale is a whole number of
 * refresh periods (see [FrameTimeScale]) and a frame past the top is clamped to it. It draws [recent] as given: no animation
 * and no state of its own, so it redraws only when a new ring arrives, once per sampling interval, and allocates nothing but
 * the one path of that draw. Without frames (no Shizuku, no reading yet) it draws the empty frame.
 */
@Composable
fun FrameTimeGraph(recent: PerfRecentFrames?, modifier: Modifier = Modifier, height: Dp = DEFAULT_HEIGHT, caption: Boolean = true) {
    val theme = LocalZTheme.current
    val model = remember(recent) {
        recent?.let { FrameTimeScale.model(it.timesUs, it.hitchFlags, it.refreshUs, MAX_COLUMNS) }
    }
    val guide = theme.textSecondary.copy(alpha = GUIDE_ALPHA)
    Column(modifier.fillMaxWidth()) {
        Canvas(Modifier.fillMaxWidth().height(height)) { drawFrameGraph(model, theme.accentStart, theme.textPrimary, guide, theme.divider) }
        if (caption && model != null) {
            Text(
                stringResource(R.string.pod_perf_graph_caption, model.referenceMs, model.ceilingMs),
                color = theme.textSecondary,
                fontSize = 11.sp,
            )
        }
    }
}

/**
 * Draws [model] on the canvas: baseline in [base], reference line in [guide], the line of the times in [line], then the bars
 * of the frames that stuttered in [spike].
 */
private fun DrawScope.drawFrameGraph(model: FrameGraphModel?, line: Color, spike: Color, guide: Color, base: Color) {
    val width = size.width
    val height = size.height
    drawLine(base, Offset(0f, height), Offset(width, height), GUIDE_WIDTH.toPx())
    if (model == null || model.heights.isEmpty()) return
    val referenceY = height - model.referenceHeight * height
    val dash = PathEffect.dashPathEffect(floatArrayOf(DASH.toPx(), DASH.toPx()))
    drawLine(guide, Offset(0f, referenceY), Offset(width, referenceY), GUIDE_WIDTH.toPx(), pathEffect = dash)
    val count = model.heights.size
    val step = width / (MAX_COLUMNS - 1)
    val left = width - (count - 1) * step
    val path = Path()
    for (i in 0 until count) {
        val x = left + i * step
        val y = height - model.heights[i] * height
        if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
    }
    drawPath(path, line, style = Stroke(width = LINE_WIDTH.toPx(), join = StrokeJoin.Round))
    for (i in 0 until count) {
        if (model.hitches[i]) {
            val x = left + i * step
            drawLine(spike, Offset(x, height), Offset(x, height - model.heights[i] * height), SPIKE_WIDTH.toPx())
        }
    }
}
