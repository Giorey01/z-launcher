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
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.perf.PerfController
import dev.zlauncher.perf.PerfMode
import dev.zlauncher.pods.PodSlot
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme

/** Id of the overlay within the Pod; the overlay's key in the settings is `builtin.perf:live`. */
const val PERF_OVERLAY_ID = "live"

/**
 * The overlay of the Performance Pod (API 4): one line with the frame rate and the temperature, and a panel with every
 * value of the last reading. It draws what [PerfController.live] holds, so it works on the second screen and in the bubble
 * alike; it reads nothing itself.
 */
fun perfOverlay(): PodSlot.Overlay = PodSlot.Overlay(
    id = PERF_OVERLAY_ID,
    label = { it.getString(R.string.pod_perf_overlay_label) },
    compact = { _, _ -> PerfCompact() },
    expanded = { _, _ -> PerfPanel() },
)

/** The one-line view: frames per second and the hottest temperature. */
@Composable
private fun PerfCompact() {
    val perf = LocalContext.current.builtinServices().perf
    val live by perf.live.collectAsState()
    val text = stringResource(R.string.pod_perf_compact, PerfLiveText.whole(PerfLiveText.fps(live)), PerfLiveText.whole(PerfLiveText.hottestC(live)))
    Text(text, color = LocalZTheme.current.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
}

/** The panel: what is running, each value the reading has, the hint about Shizuku, and the button to record or stop. */
@Composable
private fun PerfPanel() {
    val services = LocalContext.current.builtinServices()
    val perf = services.perf
    val live by perf.live.collectAsState()
    val mode by perf.mode.collectAsState()
    val privileged by perf.privileged.collectAsState()
    val theme = LocalZTheme.current
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(stringResource(modeText(mode)), color = theme.textSecondary, fontSize = 13.sp)
        val rows = PerfLiveText.rows(live)
        if (rows.isEmpty()) Text(stringResource(R.string.pod_perf_waiting), color = theme.textSecondary, fontSize = 14.sp)
        rows.forEach { (row, value) ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(stringResource(rowLabel(row)), color = theme.textPrimary, fontSize = 15.sp)
                Text(stringResource(rowFormat(row), value), color = theme.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        if (!privileged) ShizukuHint(remember { services.shizukuState() })
        RecordButton(perf, mode)
    }
}

/** What the panel says about Shizuku when the frames, GPU and CPU load are missing: why, and what state it is in. */
@Composable
private fun ShizukuHint(state: ShizukuState) {
    val theme = LocalZTheme.current
    Text(stringResource(R.string.pod_perf_needs_shizuku), color = theme.textSecondary, fontSize = 13.sp)
    val detail = when (state) {
        ShizukuState.NOT_INSTALLED -> R.string.pod_perf_shizuku_not_installed
        ShizukuState.NOT_RUNNING -> R.string.pod_perf_shizuku_not_running
        ShizukuState.NO_PERMISSION -> R.string.pod_perf_shizuku_no_permission
        ShizukuState.READY -> R.string.pod_perf_shizuku_ready
    }
    Text(stringResource(detail), color = theme.textSecondary, fontSize = 13.sp)
}

/** "Record this session" while nothing is recorded, "Stop recording" while it is. */
@Composable
private fun RecordButton(perf: PerfController, mode: PerfMode) {
    if (mode == PerfMode.RECORDING) {
        PadButton(stringResource(R.string.pod_perf_stop), onClick = { perf.stopRecording() })
    } else {
        PadButton(stringResource(R.string.pod_perf_record), onClick = { perf.recordThisSession() })
    }
}

/** The text that says what the sampler does. */
private fun modeText(mode: PerfMode): Int = when (mode) {
    PerfMode.IDLE -> R.string.pod_perf_mode_idle
    PerfMode.LIVE -> R.string.pod_perf_mode_live
    PerfMode.RECORDING -> R.string.pod_perf_mode_recording
}

/** The label of a line of the panel. */
private fun rowLabel(row: PerfRow): Int = when (row) {
    PerfRow.FPS -> R.string.pod_perf_row_fps
    PerfRow.SLOWEST_FRAME -> R.string.pod_perf_row_slowest
    PerfRow.POWER -> R.string.pod_perf_row_power
    PerfRow.TEMPERATURE -> R.string.pod_perf_row_temp
    PerfRow.CPU_LOAD -> R.string.pod_perf_row_cpu
    PerfRow.GPU_LOAD -> R.string.pod_perf_row_gpu
    PerfRow.RAM -> R.string.pod_perf_row_ram
}

/** The format of the value of a line, with its unit. */
private fun rowFormat(row: PerfRow): Int = when (row) {
    PerfRow.FPS -> R.string.pod_perf_fmt_fps
    PerfRow.SLOWEST_FRAME -> R.string.pod_perf_fmt_ms
    PerfRow.POWER -> R.string.pod_perf_fmt_mw
    PerfRow.TEMPERATURE -> R.string.pod_perf_fmt_c
    PerfRow.CPU_LOAD, PerfRow.GPU_LOAD -> R.string.pod_perf_fmt_pct
    PerfRow.RAM -> R.string.pod_perf_fmt_mb
}
