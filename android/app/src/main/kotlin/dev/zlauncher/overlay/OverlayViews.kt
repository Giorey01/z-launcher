package dev.zlauncher.overlay

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.pods.AppPodHost
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pods.PodAlive
import dev.zlauncher.ui.theme.LocalZTheme

/**
 * The compact view of an overlay as a card both surfaces share: the label over what the Pod draws. A tap, or A, runs
 * [onOpen]. A Pod that has no host in this game (it was removed meanwhile) draws nothing.
 */
@Composable
fun OverlayCard(overlay: ActiveOverlay, content: OverlayContent, onOpen: () -> Unit, modifier: Modifier = Modifier) {
    val host = content.hostFor(overlay.item.podId)
    val session = content.session
    if (host == null || session == null) return
    val theme = LocalZTheme.current
    PadTile(onOpen, modifier.fillMaxWidth()) {
        Column(Modifier.fillMaxWidth().padding(CARD_PADDING)) {
            Text(overlay.label, color = theme.textSecondary, fontSize = LABEL_SP.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            Spacer(Modifier.height(LABEL_GAP))
            Box(Modifier.fillMaxWidth()) { overlay.item.slot.compact(host, session) }
        }
    }
}

/**
 * The expanded view of an overlay, drawn by its Pod. While it is on screen the Pod counts as having something drawn, so a
 * process that dies meanwhile is held against it (`docs/spec/pods.md` §10).
 */
@Composable
fun OverlayExpanded(app: AppViewModel, overlay: ActiveOverlay, content: OverlayContent, modifier: Modifier = Modifier) {
    val host = content.hostFor(overlay.item.podId)
    val session = content.session
    if (host == null || session == null) return
    (host as? AppPodHost)?.let { PodAlive(app, it, overlay.item.podId) }
    Box(modifier) { overlay.item.slot.expanded(host, session) }
}

/** Padding inside a card. */
private val CARD_PADDING = 14.dp

/** Space between the label of a card and the Pod's view. */
private val LABEL_GAP = 6.dp

/** Size of the label of a card, in sp. */
private const val LABEL_SP = 12
