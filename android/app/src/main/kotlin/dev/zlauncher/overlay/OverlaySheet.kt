package dev.zlauncher.overlay

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** Width of the sheet over the game. */
val SHEET_WIDTH = 340.dp

/** Height the expanded view of the selected overlay gets in the sheet, which scrolls as a whole. */
private val EXPANDED_HEIGHT = 260.dp

/** Space inside the sheet and between its parts. */
private val GAP = 12.dp

/**
 * The sheet of the floating surface (`docs/spec/overlay.md` §3): the game's title and a close button, the compact view of
 * every overlay that is on, and under them the expanded view of the one the user picked (the first at the start). It is
 * at most [maxHeight] tall and scrolls when the views need more; [onClose] gives the screen back to the bubble.
 */
@Composable
fun OverlaySheet(app: AppViewModel, content: OverlayContent, maxHeight: Dp, onClose: () -> Unit) {
    val theme = LocalZTheme.current
    var selected by remember { mutableStateOf(content.overlays.firstOrNull()?.key) }
    ZPanel(Modifier.width(SHEET_WIDTH).heightIn(max = maxHeight)) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(GAP),
            verticalArrangement = Arrangement.spacedBy(GAP),
        ) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Text(
                    content.session?.game?.displayTitle.orEmpty(),
                    Modifier.weight(1f),
                    color = theme.textPrimary,
                    fontSize = TITLE_SP.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
                PadButton(stringResource(R.string.overlay_close), onClose)
            }
            content.overlays.forEach { overlay -> OverlayCard(overlay, content, { selected = overlay.key }) }
            content.overlays.firstOrNull { it.key == selected }?.let {
                OverlayExpanded(app, it, content, Modifier.fillMaxWidth().height(EXPANDED_HEIGHT))
            }
        }
    }
}

/** Size of the game's title, in sp. */
private const val TITLE_SP = 18
