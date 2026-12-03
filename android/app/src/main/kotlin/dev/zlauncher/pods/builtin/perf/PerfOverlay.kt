package dev.zlauncher.pods.builtin.perf

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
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
import dev.zlauncher.overlay.LocalOverlaySurface
import dev.zlauncher.overlay.SurfaceKind
import dev.zlauncher.perf.PerfMode
import dev.zlauncher.pods.OverlaySession
import dev.zlauncher.pods.PodSlot
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.theme.LocalZTheme

/** Id of the overlay within the Pod; the overlay's key in the settings is `builtin.perf:live`. */
const val PERF_OVERLAY_ID = "live"

/**
 * The overlay of the Performance Pod (API 4, `docs/spec/overlay.md` section 7). Over a game, on the bubble and its sheet, the
 * compact view is one line (frame rate and temperature, level 1) and the expanded one the level the user chose, with the graph of
 * the frame times. On the second display the compact card and the full page both show the chosen level, laid out to fit that
 * screen without scrolling. It reads what [dev.zlauncher.perf.PerfController] holds; it reads nothing itself.
 */
fun perfOverlay(): PodSlot.Overlay = PodSlot.Overlay(
    id = PERF_OVERLAY_ID,
    label = { it.getString(R.string.pod_perf_overlay_label) },
    compact = { _, _ -> PerfCompact() },
    expanded = { _, session -> PerfPanel(session) },
)

/** The compact view: one line over the game, the chosen level on the second display. */
@Composable
private fun PerfCompact() {
    val perf = LocalContext.current.builtinServices().perf
    if (LocalOverlaySurface.current == SurfaceKind.SECOND_SCREEN) {
        PerfLevelPanel(perf, dense = true)
        return
    }
    val live by perf.live.collectAsState()
    val text = stringResource(R.string.pod_perf_compact, PerfLiveText.whole(PerfLiveText.fps(live)), PerfLiveText.whole(PerfLiveText.hottestC(live)))
    Text(text, color = LocalZTheme.current.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
}

/**
 * The expanded view: what is running, the chosen level (dense on the second display), the hint about Shizuku when something
 * needs it, the level button, the switch "record this game every time" and the button to record or stop. It scrolls.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun PerfPanel(session: OverlaySession) {
    val services = LocalContext.current.builtinServices()
    val perf = services.perf
    val mode by perf.mode.collectAsState()
    val level by perf.level.collectAsState()
    val privileged by perf.privileged.collectAsState()
    val dense = LocalOverlaySurface.current == SurfaceKind.SECOND_SCREEN
    val theme = LocalZTheme.current
    Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(stringResource(modeText(mode)), color = theme.textSecondary, fontSize = 13.sp)
        PerfLevelPanel(perf, dense)
        if (!privileged) ShizukuHint(remember { services.shizukuState() }, brief = dense)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            LevelButton(perf, level)
            AlwaysToggle(session.game.id)
            RecordButton(perf, mode)
        }
    }
}

/** The text that says what the sampler does. */
private fun modeText(mode: PerfMode): Int = when (mode) {
    PerfMode.IDLE -> R.string.pod_perf_mode_idle
    PerfMode.LIVE -> R.string.pod_perf_mode_live
    PerfMode.RECORDING -> R.string.pod_perf_mode_recording
}
