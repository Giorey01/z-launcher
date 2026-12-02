package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.perfIntervalChoices
import dev.zlauncher.core.nativecore.perfLevelChoices
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/** Width of the dialog. */
private val DIALOG_WIDTH = 560.dp

/** Milliseconds in a second, to write an interval in seconds. */
private const val MS_PER_SECOND = 1000f

/**
 * The settings of the Performance Pod: how often the game is measured and which detail level the overlay shows
 * (`docs/spec/perf.md` sections 6 and 6.1). Both are kept by the core; the overlay offers the level too. A dialog like the other
 * Pods' screens; B leaves it.
 */
@Composable
fun PerfSettingsScreen(host: PodHost) {
    val theme = LocalZTheme.current
    val core = LocalContext.current.builtinServices().core
    val scope = rememberCoroutineScope()
    val intervals = remember { perfIntervalChoices().map { it.toInt() } }
    val levels = remember { perfLevelChoices().map { it.toInt() } }
    var interval by remember { mutableIntStateOf(0) }
    var level by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) {
        runCatching {
            interval = core.call { it.perfIntervalMs() }.toInt()
            level = core.call { it.perfLevel() }.toInt()
        }
    }
    Box(Modifier.fillMaxSize()) {
        PodDialog(stringResource(R.string.pod_perf_settings_title), host::close, maxWidth = DIALOG_WIDTH) {
            Text(stringResource(R.string.pod_perf_settings_help), color = theme.textSecondary, fontSize = 14.sp)
            Text(stringResource(R.string.pod_perf_settings_interval), color = theme.textPrimary, fontSize = 16.sp)
            ChoiceRow(intervals.map { stringResource(R.string.pod_perf_fmt_interval, it / MS_PER_SECOND) }, intervals.indexOf(interval)) { picked ->
                scope.launch { runCatching { interval = core.call { it.setPerfIntervalMs(intervals[picked].toUInt()) }.toInt() } }
            }
            Text(stringResource(R.string.pod_perf_level_label), color = theme.textPrimary, fontSize = 16.sp)
            ChoiceRow(levels.map { stringResource(PerfLevels.nameOf(it)) }, levels.indexOf(level)) { picked ->
                scope.launch { runCatching { level = core.call { it.setPerfLevel(levels[picked].toUInt()) }.toInt() } }
            }
            PadButton(stringResource(R.string.overlay_close), host::close)
        }
    }
}
