package dev.zlauncher.pods.builtin

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.TodayPlay
import dev.zlauncher.pods.OverlaySession
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodSlot
import dev.zlauncher.ui.info.formatDuration
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.delay
import java.util.TimeZone

/** Milliseconds in a second. */
private const val MS = 1000L

/** How often the time played in the session is worked out again, in milliseconds. */
private const val TICK_MS = 15_000L

/** The overlay of the Log Pod (API 4): the time played in this session, and today's play. */
fun logOverlay(): PodSlot.Overlay = PodSlot.Overlay(
    id = "today",
    label = { it.getString(R.string.pod_log_overlay_label) },
    compact = { _, session -> SessionTime(session) },
    expanded = { host, session -> TodayPanel(host, session) },
)

/** Seconds of the session so far at [nowMs]; never negative if the clock moved back. */
fun sessionSeconds(session: OverlaySession, nowMs: Long): Long = ((nowMs - session.startedAtMs) / MS).coerceAtLeast(0L)

/** The time played in the session, as one line that follows the clock. */
@Composable
private fun SessionTime(session: OverlaySession) {
    val context = LocalContext.current
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(session) {
        while (true) {
            now = System.currentTimeMillis()
            delay(TICK_MS)
        }
    }
    val text = context.getString(R.string.pod_log_overlay_session, formatDuration(context, sessionSeconds(session, now)))
    Text(text, color = LocalZTheme.current.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
}

/** Today's total over all games and the sessions of the day, newest first. */
@Composable
private fun TodayPanel(host: PodHost, session: OverlaySession) {
    val context = LocalContext.current
    val theme = host.theme
    val today by produceState<TodayPlay?>(null, session) {
        val now = System.currentTimeMillis()
        value = runCatching {
            context.builtinServices().core.call { it.todayPlay(now / MS, TimeZone.getDefault().getOffset(now) / MS) }
        }.getOrNull()
    }
    val play = today ?: return
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            context.getString(R.string.pod_log_overlay_today, formatDuration(context, play.totalSeconds)),
            color = theme.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.SemiBold,
        )
        if (play.sessions.isEmpty()) {
            Text(stringResource(R.string.pod_log_overlay_none), color = theme.textSecondary, fontSize = 14.sp)
        }
        LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            items(play.sessions, key = { "${it.gameId}:${it.startedAt}" }) { row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(row.title, Modifier.weight(1f), color = theme.textPrimary, fontSize = 14.sp, maxLines = 1)
                    Text(formatDuration(context, row.seconds), color = theme.textSecondary, fontSize = 14.sp)
                }
            }
        }
    }
}
