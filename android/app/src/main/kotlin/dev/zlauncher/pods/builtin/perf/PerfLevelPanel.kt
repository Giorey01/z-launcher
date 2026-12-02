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
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.perf.PerfController
import dev.zlauncher.ui.theme.LocalZTheme

/** Sizes of the panel on the sheet over a game: small, because every redraw over the game costs composition. */
private val SMALL = PanelSize(fpsSp = 30, rowSp = 14, graphHeight = 72.dp)

/** Sizes of the panel on the second display: the whole screen is free. */
private val LARGE = PanelSize(fpsSp = 64, rowSp = 20, graphHeight = 200.dp)

/** Sizes of the parts of the panel. */
private class PanelSize(val fpsSp: Int, val rowSp: Int, val graphHeight: Dp)

/**
 * What the chosen detail level shows (`docs/spec/perf.md` section 6.1): the frame rate, the graph of the frame times from level 2,
 * and from level 3 the lines of the loads, temperatures and the rest. It draws what [PerfController] holds and nothing else, with
 * no animation: it is recomposed once for each new reading, at the sampling interval. [large] is the second display, which
 * gives it the whole screen: bigger numbers, a taller graph and two columns of lines.
 */
@Composable
fun PerfLevelPanel(perf: PerfController, large: Boolean, modifier: Modifier = Modifier) {
    val live by perf.live.collectAsState()
    val recent by perf.recent.collectAsState()
    val level by perf.level.collectAsState()
    val privileged by perf.privileged.collectAsState()
    val size = if (large) LARGE else SMALL
    val theme = LocalZTheme.current
    val model = remember(level, live, recent, privileged) { PerfLevels.panel(level, live, recent, privileged) }
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (live == null) {
            Text(stringResource(R.string.pod_perf_waiting), color = theme.textSecondary, fontSize = size.rowSp.sp)
            return@Column
        }
        model.lines.firstOrNull { it.line == PerfLine.FPS }?.let { FpsHeadline(it, size) }
        if (PerfLevels.showsGraph(level)) FrameTimeGraph(recent, height = size.graphHeight, caption = large)
        val rest = model.lines.filter { it.line != PerfLine.FPS }
        if (large) TwoColumns(rest, size) else rest.forEach { LineRow(it, size) }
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
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) { column.forEach { LineRow(it, size) } }
        }
    }
}

/** One line: its label at the left and its value at the right, or a dash and the reason it has none. */
@Composable
private fun LineRow(item: PerfLineValue, size: PanelSize) {
    val theme = LocalZTheme.current
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(stringResource(item.line.label), color = theme.textPrimary, fontSize = size.rowSp.sp)
        val value = item.value
        if (value != null) {
            Text(stringResource(item.line.format, value), color = theme.textPrimary, fontSize = size.rowSp.sp, fontWeight = FontWeight.SemiBold)
        } else {
            Text("$NO_VALUE · " + stringResource(gapText(item.gap ?: PerfGap.NOT_READABLE)), color = theme.textSecondary, fontSize = size.rowSp.sp)
        }
    }
}

/** The words for a missing value. */
private fun gapText(gap: PerfGap): Int = when (gap) {
    PerfGap.NEEDS_SHIZUKU -> R.string.pod_perf_gap_shizuku
    PerfGap.NOT_READABLE -> R.string.pod_perf_gap_unreadable
}
