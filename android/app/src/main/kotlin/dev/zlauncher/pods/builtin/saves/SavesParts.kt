package dev.zlauncher.pods.builtin.saves

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme

/** A square button with an icon, for the headers of the second display. */
@Composable
internal fun IconTile(icon: ImageVector, label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    PadTile(onClick, modifier.size(44.dp)) {
        Box(Modifier.size(44.dp), contentAlignment = Alignment.Center) {
            Icon(icon, label, Modifier.size(22.dp), tint = LocalZTheme.current.textPrimary)
        }
    }
}

/** A button with a short label, lower than the launcher's usual one so a row of them fits a small screen. */
@Composable
internal fun CompactButton(label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    PadTile(onClick, modifier) {
        Text(
            label, Modifier.padding(horizontal = 16.dp, vertical = 10.dp), color = LocalZTheme.current.textPrimary,
            fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
    }
}

/** A line that says something cannot be reached; a press says why and what to do. */
@Composable
internal fun NoticeLine(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    PadTile(onClick, modifier) {
        Text(
            text, Modifier.padding(horizontal = 12.dp, vertical = 8.dp), color = LocalZTheme.current.accentStart,
            fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis,
        )
    }
}

/** The name of a place of saves: the emulator, the place and whether it is shared. */
@Composable
internal fun scopeName(scope: dev.zlauncher.core.nativecore.SaveScope): String {
    val shared = if (scope.kind == SHARED) " (" + stringResource(R.string.saves_scope_shared) + ")" else ""
    return scope.emulatorName + " · " + scope.label + shared
}
