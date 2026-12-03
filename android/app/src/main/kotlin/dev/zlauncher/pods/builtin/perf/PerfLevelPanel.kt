package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.PerfRecentFrames
import dev.zlauncher.perf.PerfController
import dev.zlauncher.ui.theme.LocalZTheme

/** Sizes of the panel on the sheet over a game: small, because every redraw over the game costs composition. */
private val SMALL = PanelSize(fpsSp = 30, rowSp = 14, lineSp = 20, rowGap = 6.dp, graphHeight = 72.dp)

/**
 * Sizes of the panel on the second display. That screen is small (about 540 by 470 dp on a dual-screen handheld) and the
 * panel must fit it at the fullest level with every value served, under the title and the Play time card.
 */
private val DENSE = PanelSize(fpsSp = 28, rowSp = 13, lineSp = 16, rowGap = 2.dp, graphHeight = 44.dp)

/** Sizes of the parts of the panel. */
private class PanelSize(val fpsSp: Int, val rowSp: Int, val lineSp: Int, val rowGap: Dp, val graphHeight: Dp)

/**
 * What the chosen detail level shows (`docs/spec/perf.md` section 6.1): the frame rate, the graph of the frame times from level 2,
 * and from level 3 the lines of the loads, temperatures and the rest. It draws what [PerfController] holds and nothing else, with
 * no animation: it is recomposed once for each new reading, at the sampling interval. [dense] is the second display, where
 * everything must fit without scrolling: the graph beside the frame rate, two columns of tight lines, a dash alone for a value
 * that cannot be read and one legend for the dashes.
 */
@Composable
fun PerfLevelPanel(perf: PerfController, dense: Boolean, modifier: Modifier = Modifier) {
    val live by perf.live.collectAsState()
    val recent by perf.recent.collectAsState()
    val level by perf.level.collectAsState()
    val privileged by perf.privileged.collectAsState()
    val size = if (dense) DENSE else SMALL
    val theme = LocalZTheme.current
    val model = remember(level, live, recent, privileged) { PerfLevels.panel(level, live, recent, privileged) }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (live == null) {
            Text(stringResource(R.string.pod_perf_waiting), color = theme.textSecondary, fontSize = size.rowSp.sp)
            return@Column
        }
        val fps = model.lines.firstOrNull { it.line == PerfLine.FPS }
        val rest = model.lines.filter { it.line != PerfLine.FPS }
        if (dense) {
            DenseBody(fps, rest, recent.takeIf { model.graph }, model.graph, size)
        } else {
            fps?.let { FpsHeadline(it, size) }
            if (model.graph) FrameTimeGraph(recent, height = size.graphHeight, caption = false)
            rest.forEach { LineRow(it, size, reason = true) }
        }
    }
}

/** The panel on the second display: frame rate and graph in one band, then the lines in two columns. */
@Composable
private fun DenseBody(fps: PerfLineValue?, rest: List<PerfLineValue>, recent: PerfRecentFrames?, graph: Boolean, size: PanelSize) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        fps?.let { FpsHeadline(it, size) }
        if (graph) FrameTimeGraph(recent, Modifier.weight(1f), height = size.graphHeight, caption = false)
    }
    if (rest.isEmpty()) return
    TwoColumns(rest, size)
    if (rest.any { it.value == null }) {
        val legend = "$NO_VALUE = " + stringResource(gapText(PerfGap.NOT_READABLE))
        Text(legend, color = LocalZTheme.current.textSecondary, fontSize = size.rowSp.sp, lineHeight = size.lineSp.sp)
    }
}

/** The frame rate in big type, or the dash with the reason when there is none. */
@Composable
private fun FpsHeadline(item: PerfLineValue, size: PanelSize) {
    val theme = LocalZTheme.current
    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(PerfLiveText.whole(item.value), color = theme.textPrimary, fontSize = size.fpsSp.sp, fontWeight = FontWeight.Bold)
        Text("FPS", color = theme.textSecondary, fontSize = size.rowSp.sp)
        item.gap?.let { Text(stringResource(gapText(it)), color = theme.textSecondary, fontSize = size.rowSp.sp) }
    }
}

/** [lines] split in two columns of the same height. */
@Composable
private fun TwoColumns(lines: List<PerfLineValue>, size: PanelSize) {
    val half = (lines.size + 1) / 2
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        listOf(lines.take(half), lines.drop(half)).forEach { column ->
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(size.rowGap)) {
                column.forEach { LineRow(it, size, reason = false) }
            }
        }
    }
}

/** One line: its label at the left and its value at the right, or a dash, followed by why when [reason] is asked. */
@Composable
private fun LineRow(item: PerfLineValue, size: PanelSize, reason: Boolean) {
    val theme = LocalZTheme.current
    val value = item.value
    val text = when {
        value != null -> stringResource(item.line.format, value)
        reason -> "$NO_VALUE · " + stringResource(gapText(item.gap ?: PerfGap.NOT_READABLE))
        else -> NO_VALUE
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            stringResource(item.line.label), Modifier.weight(1f), color = theme.textPrimary, fontSize = size.rowSp.sp,
            lineHeight = size.lineSp.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
        Text(
            text, color = if (value != null) theme.textPrimary else theme.textSecondary, fontSize = size.rowSp.sp,
            lineHeight = size.lineSp.sp, fontWeight = if (value != null) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1,
        )
    }
}

/** The words for a missing value. */
private fun gapText(gap: PerfGap): Int = when (gap) {
    PerfGap.NEEDS_SHIZUKU -> R.string.pod_perf_gap_shizuku
    PerfGap.NOT_READABLE -> R.string.pod_perf_gap_unreadable
}
