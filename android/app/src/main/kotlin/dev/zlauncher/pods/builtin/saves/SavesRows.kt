package dev.zlauncher.pods.builtin.saves

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SaveEmulator
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** The row of one scope: what it is, what it holds now, its last version, and the buttons that act on it. */
@Composable
internal fun ScopeRow(state: SavesState, scope: SaveScope, withGame: Boolean) {
    val theme = LocalZTheme.current
    ZPanel(Modifier.fillMaxWidth(), RoundedCornerShape(14.dp), elevation = 2.dp) {
        Column(Modifier.fillMaxWidth().padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            val title = listOfNotNull(scope.gameTitle.takeIf { withGame }, scope.emulatorName, scope.label).joinToString(" · ")
            Text(title, color = theme.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
            val reach = scope.unreachable
            if (reach != null) {
                Text(stringResource(reachRes(reach), scope.emulatorName), color = theme.textSecondary, fontSize = 13.sp)
            } else {
                val files = stringResource(R.string.saves_files_size, scope.files.size, formatSize(scope.bytes.toLong()))
                Text(files, color = theme.textSecondary, fontSize = 13.sp)
            }
            val last = scope.versions.firstOrNull()
            val lastText = last?.let { stringResource(R.string.saves_last, formatMoment(it.createdAt)) } ?: stringResource(R.string.saves_never)
            Text(lastText, color = theme.textSecondary, fontSize = 13.sp)
            ScopeButtons(state, scope)
        }
    }
}

/** The buttons of a scope: take a snapshot (when it can be read) and open its versions. */
@Composable
private fun ScopeButtons(state: SavesState, scope: SaveScope) {
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (scope.unreachable == null) {
            PadButton(stringResource(R.string.saves_snapshot), { state.snapshot(scope.scope) })
        }
        PadButton(stringResource(R.string.saves_versions, scope.versions.size), { state.dialog = SavesDialog.Versions(scope.scope) })
    }
}

/** The line of an emulator whose saves cannot be reached, with the button that says what to do. */
@Composable
internal fun EmulatorWarning(state: SavesState, emulator: SaveEmulator) {
    val theme = LocalZTheme.current
    ZPanel(Modifier.fillMaxWidth(), RoundedCornerShape(14.dp), elevation = 2.dp) {
        Row(Modifier.fillMaxWidth().padding(14.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                val title = stringResource(R.string.saves_unreachable_title) + " · " + emulator.name
                Text(title, color = theme.textPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                Text(stringResource(reachRes(emulator.reach), emulator.name), color = theme.textSecondary, fontSize = 13.sp)
            }
            PadButton(stringResource(actionRes(emulator.reach)), { state.dialog = SavesDialog.Unreachable(emulator) })
        }
    }
}

/** The label of the main action of a reach code. */
private fun actionRes(code: String): Int = when (code) {
    "NEEDS_ALL_FILES" -> R.string.saves_grant_files
    "SHIZUKU_NOT_INSTALLED", "SHIZUKU_NOT_RUNNING" -> R.string.saves_open_shizuku
    "SHIZUKU_NO_PERMISSION" -> R.string.saves_request_shizuku
    else -> R.string.saves_choose_folder
}
