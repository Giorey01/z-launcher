package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.core.nativecore.perfLevelChoices
import dev.zlauncher.perf.PerfController
import dev.zlauncher.perf.PerfMode
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/**
 * What the panel says about Shizuku when frames, GPU or CPU load are missing: why, and what state it is in. [brief] keeps
 * the state alone, for the second display.
 */
@Composable
internal fun ShizukuHint(state: ShizukuState, brief: Boolean) {
    val theme = LocalZTheme.current
    if (!brief) Text(stringResource(R.string.pod_perf_needs_shizuku), color = theme.textSecondary, fontSize = 13.sp)
    val detail = when (state) {
        ShizukuState.NOT_INSTALLED -> R.string.pod_perf_shizuku_not_installed
        ShizukuState.NOT_RUNNING -> R.string.pod_perf_shizuku_not_running
        ShizukuState.NO_PERMISSION -> R.string.pod_perf_shizuku_no_permission
        ShizukuState.READY -> R.string.pod_perf_shizuku_ready
    }
    Text(stringResource(detail), color = theme.textSecondary, fontSize = 13.sp, lineHeight = 16.sp)
}

/** A button of the overlay's panel: shorter than [PadButton], so the three of them fit the second display. */
@Composable
private fun ActionButton(label: String, onClick: () -> Unit) {
    PadTile(onClick) {
        Text(
            label, Modifier.padding(horizontal = 12.dp, vertical = 8.dp), color = LocalZTheme.current.textPrimary,
            fontSize = 13.sp, lineHeight = 18.sp, fontWeight = FontWeight.SemiBold,
        )
    }
}

/** "Record this session" while nothing is recorded, "Stop recording" while it is. */
@Composable
internal fun RecordButton(perf: PerfController, mode: PerfMode) {
    if (mode == PerfMode.RECORDING) {
        ActionButton(stringResource(R.string.pod_perf_stop), onClick = { perf.stopRecording() })
    } else {
        ActionButton(stringResource(R.string.pod_perf_record), onClick = { perf.recordThisSession() })
    }
}

/** The button that goes to the next detail level (after the last, the first); its label says the level and what it shows. */
@Composable
internal fun LevelButton(perf: PerfController, level: Int) {
    val choices = remember { perfLevelChoices().map { it.toInt() } }
    val label = stringResource(R.string.pod_perf_level_button, level, choices.size, stringResource(PerfLevels.nameOf(level)))
    ActionButton(label, onClick = { perf.setLevel(PerfLevels.next(level, choices)) })
}

/** "Recording this game every time: on/off"; a press flips it. The choice is the core's (`perf_games`). */
@Composable
internal fun AlwaysToggle(gameId: Long) {
    val core = LocalContext.current.builtinServices().core
    val scope = rememberCoroutineScope()
    var tick by remember { mutableIntStateOf(0) }
    val always by produceState<Boolean?>(null, gameId, tick) { value = runCatching { core.call { it.perfGameAlways(gameId) } }.getOrNull() }
    val on = always ?: return
    val label = stringResource(if (on) R.string.pod_perf_always_on else R.string.pod_perf_always_off)
    ActionButton(label, onClick = { scope.launch { runCatching { core.call { it.setPerfGameAlways(gameId, !on) } }; tick++ } })
}

/** A row of choices, the chosen one marked; [onPick] gets the index of the one pressed. */
@Composable
internal fun ChoiceRow(labels: List<String>, chosen: Int, onPick: (Int) -> Unit) {
    Row(
        Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        labels.forEachIndexed { index, label ->
            PadButton(if (index == chosen) "● $label" else label, onClick = { onPick(index) })
        }
    }
}
