package dev.zlauncher.pods.builtin.perf

import android.content.Context
import android.text.format.DateFormat
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.PerfRunInfo
import dev.zlauncher.core.nativecore.PerfSeries
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.info.formatDay
import dev.zlauncher.ui.info.formatDuration
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme
import java.util.Date
import kotlinx.coroutines.launch

/** Points the core reduces a saved series to for a chart (a phone-sized chart cannot show more columns). */
private const val CHART_POINTS = 300u

/** Seconds of a recording shown as time played. */
private const val MS_PER_SECOND = 1000L

/**
 * The Performance tab of a game (RF-92, `docs/spec/perf.md` section 8): the switch "record this game every time", the list of its
 * recordings (date, length, frame rate, 1% low and stutters), and for the one the user opens the charts of the frame rate and of the
 * slowest frame over time with the stutters marked, and the comparison with another recording. B steps back out of a recording.
 */
@Composable
fun PerfTab(host: PodHost, game: GameEntry) {
    val core = LocalContext.current.builtinServices().core
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    var selected by remember { mutableStateOf<Long?>(null) }
    var picking by remember { mutableStateOf(false) }
    var other by remember { mutableStateOf<Long?>(null) }
    val runs by produceState<List<PerfRunInfo>?>(null, game.id, tick) {
        value = runCatching { core.call { it.perfRuns(game.id) } }.getOrDefault(emptyList())
    }
    BackHandler(enabled = selected != null) {
        when {
            other != null -> other = null
            picking -> picking = false
            else -> selected = null
        }
    }
    val list = runs ?: return
    val current = list.firstOrNull { it.id == selected }
    val second = list.firstOrNull { it.id == other }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        AlwaysToggle(game.id)
        when {
            list.isEmpty() -> Note(stringResource(R.string.pod_perf_runs_none))
            current == null -> RunList(list) { selected = it.id }
            second != null -> CompareView(core, current, second) { other = null }
            picking -> RunList(list.filter { it.id != current.id }) { other = it.id; picking = false }
            else -> RunDetail(core, current, { picking = true }) {
                scope.launch {
                    runCatching { core.call { it.perfDeleteRun(current.id) } }
                    selected = null
                    tick++
                }
            }
        }
    }
}

/** A line of text, centred in the space it has. */
@Composable
private fun Note(text: String) {
    Text(text, Modifier.fillMaxWidth().padding(16.dp), color = LocalZTheme.current.textSecondary, fontSize = 16.sp)
}

/** The recordings, newest first; A opens one (or picks it, when the list is a choice for a comparison). */
@Composable
private fun RunList(runs: List<PerfRunInfo>, onPick: (PerfRunInfo) -> Unit) {
    val context = LocalContext.current
    val theme = LocalZTheme.current
    runs.forEach { run ->
        PadTile({ onPick(run) }, Modifier.fillMaxWidth()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(runTitle(context, run), color = theme.textPrimary, fontSize = 16.sp)
                Text(runSummary(run), color = theme.textSecondary, fontSize = 13.sp)
            }
        }
    }
}

/** "7 Mar 2026 21:04 · 45 min" for a recording. */
private fun runTitle(context: Context, run: PerfRunInfo): String {
    val time = DateFormat.getTimeFormat(context).format(Date(run.startedAt * MS_PER_SECOND))
    val length = formatDuration(context, (run.endedAt - run.startedAt).coerceAtLeast(0L))
    return context.getString(R.string.pod_perf_run_item, "${formatDay(context, run.startedAt)} $time", length)
}

/** The one line a recording is listed with: its frame rates and stutters, or why it has none. */
@Composable
private fun runSummary(run: PerfRunInfo): String {
    val fps = run.fpsAvg
    val note = if (run.complete) "" else " · " + stringResource(R.string.pod_perf_run_interrupted)
    if (fps == null) return stringResource(R.string.pod_perf_run_no_frames) + note
    return stringResource(R.string.pod_perf_run_stats, fps, run.fpsLow1 ?: fps, (run.hitches ?: 0u).toInt()) + note
}

/** One recording: its figures, the two charts, and the buttons to compare it with another and to delete it (a second press confirms). */
@Composable
private fun RunDetail(core: CoreProvider, run: PerfRunInfo, onCompare: () -> Unit, onDelete: () -> Unit) {
    val theme = LocalZTheme.current
    val series by produceState<PerfSeries?>(null, run.id) {
        value = runCatching { core.call { it.perfRunSeries(run.id, CHART_POINTS) } }.getOrNull()
    }
    var confirm by remember(run.id) { mutableStateOf(false) }
    Text(runTitle(LocalContext.current, run), color = theme.textPrimary, fontSize = 18.sp)
    Text(runSummary(run), color = theme.textSecondary, fontSize = 14.sp)
    series?.takeIf { run.fpsAvg != null }?.let { data ->
        val fps = PerfRunMath.fpsChart(data)
        val slowest = PerfRunMath.slowestChart(data)
        Text(stringResource(R.string.pod_perf_chart_fps), color = theme.textPrimary, fontSize = 14.sp)
        PerfRunChart(fps, stringResource(R.string.pod_perf_fmt_fps, fps.ceiling))
        Text(stringResource(R.string.pod_perf_chart_slowest), color = theme.textPrimary, fontSize = 14.sp)
        PerfRunChart(slowest, stringResource(R.string.pod_perf_fmt_ms, slowest.ceiling))
    }
    PadButton(stringResource(R.string.pod_perf_compare_with), onCompare)
    PadButton(
        stringResource(if (confirm) R.string.pod_perf_run_delete_confirm else R.string.pod_perf_run_delete),
        { if (confirm) onDelete() else confirm = true },
    )
}
