package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.PerfComparison
import dev.zlauncher.core.nativecore.PerfFrameDelta
import dev.zlauncher.core.nativecore.PerfFrameStat
import dev.zlauncher.core.nativecore.PerfRunInfo
import dev.zlauncher.ui.info.formatDay
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme

/**
 * The comparison of two recordings (RF-92, `perf_compare`): for each frame statistic the value in the first, in the second, the
 * change in percent and whether the second is better or worse (more frames per second is better, more milliseconds or stutters
 * is not; the core only gives the difference, `docs/spec/perf.md` section 5). [onDone] goes back to the recordings.
 */
@Composable
fun CompareView(core: CoreProvider, first: PerfRunInfo, second: PerfRunInfo, onDone: () -> Unit) {
    val theme = LocalZTheme.current
    val context = LocalContext.current
    val comparison by produceState<PerfComparison?>(null, first.id, second.id) {
        value = runCatching { core.call { it.perfCompare(first.id, second.id) } }.getOrNull()
    }
    Text(
        stringResource(R.string.pod_perf_compare_title, formatDay(context, first.startedAt)),
        color = theme.textSecondary,
        fontSize = 13.sp,
    )
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        comparison?.frames?.filter { it.delta.a != null || it.delta.b != null }?.forEach { StatRow(it) }
    }
    PadButton(stringResource(R.string.pod_perf_compare_done), onDone)
}

/** One statistic: its name, the two values with the change, and the verdict. */
@Composable
private fun StatRow(item: PerfFrameDelta) {
    val theme = LocalZTheme.current
    val verdict = PerfRunMath.verdict(item.stat, item.delta)
    val change = PerfRunMath.percentText(item.delta) ?: NO_VALUE
    val text = stringResource(R.string.pod_perf_delta, statText(item.stat, item.delta.a), statText(item.stat, item.delta.b), change)
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(statLabel(item.stat)), color = theme.textPrimary, fontSize = 15.sp)
            Text(text, color = theme.textSecondary, fontSize = 13.sp)
        }
        VerdictText(verdict)
    }
}

/** "better" in the theme's accent, "worse" in plain text, nothing when there is no change. */
@Composable
private fun VerdictText(verdict: PerfVerdict) {
    val theme = LocalZTheme.current
    val (text, color) = when (verdict) {
        PerfVerdict.BETTER -> R.string.pod_perf_verdict_better to theme.accentStart
        PerfVerdict.WORSE -> R.string.pod_perf_verdict_worse to theme.textPrimary
        PerfVerdict.SAME -> return
    }
    Text(stringResource(text), color = color, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
}

/** [value] of [stat] with its unit, or [NO_VALUE] when that recording has none. */
@Composable
private fun statText(stat: PerfFrameStat, value: Double?): String =
    if (value == null) NO_VALUE else stringResource(statFormat(stat), value)

/** The name of a statistic. */
private fun statLabel(stat: PerfFrameStat): Int = when (stat) {
    PerfFrameStat.FPS_AVG -> R.string.pod_perf_stat_fps_avg
    PerfFrameStat.FPS_LOW1 -> R.string.pod_perf_stat_fps_low1
    PerfFrameStat.FPS_LOW01 -> R.string.pod_perf_stat_fps_low01
    PerfFrameStat.FPS_MIN -> R.string.pod_perf_stat_fps_min
    PerfFrameStat.FPS_MAX -> R.string.pod_perf_stat_fps_max
    PerfFrameStat.FRAME_TIME_AVG_MS -> R.string.pod_perf_stat_frame_avg
    PerfFrameStat.FRAME_TIME_MAX_MS -> R.string.pod_perf_stat_frame_max
    PerfFrameStat.HITCHES -> R.string.pod_perf_stat_hitches
}

/** The format of a statistic's value: frames per second, milliseconds, or a count. */
private fun statFormat(stat: PerfFrameStat): Int = when (stat) {
    PerfFrameStat.FRAME_TIME_AVG_MS, PerfFrameStat.FRAME_TIME_MAX_MS -> R.string.pod_perf_fmt_ms
    PerfFrameStat.HITCHES -> R.string.pod_perf_fmt_count
    else -> R.string.pod_perf_fmt_fps
}
