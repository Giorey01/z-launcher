package dev.zlauncher.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.KeyCheck
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/** Width of the key editor. */
private val DIALOG_WIDTH = 520.dp

/**
 * The SteamGridDB key editor: the user pastes the key (it is long, so Paste is the main way in), it is checked with
 * SteamGridDB and stored only when it is accepted, or when SteamGridDB cannot be reached. The stored key is never
 * shown back.
 */
@Composable
fun SgdbKeyDialog(app: AppViewModel, onClose: () -> Unit) {
    val theme = LocalZTheme.current
    val clipboard = LocalClipboardManager.current
    val scope = rememberCoroutineScope()
    var key by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<Int?>(null) }
    var checking by remember { mutableStateOf(false) }
    val hasKey = app.settings.data.hasSgdbKey
    val save: () -> Unit = {
        checking = true
        scope.launch {
            status = saveKey(app, key.trim())
            checking = false
            if (status == null) onClose()
        }
    }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    PodDialog(stringResource(R.string.st_steamgrid), onClose, maxWidth = DIALOG_WIDTH) {
        Text(stringResource(R.string.st_sgdb_key_help), color = theme.textSecondary, fontSize = 14.sp)
        OutlinedTextField(
            key,
            { key = it; status = null },
            Modifier.fillMaxWidth().focusRequester(first),
            singleLine = true,
            label = { Text(stringResource(R.string.st_sgdb_key_label)) },
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
        )
        status?.let { Text(stringResource(it), color = theme.accentStart, fontSize = 14.sp) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            PadButton(stringResource(R.string.st_sgdb_paste), { clipboard.getText()?.text?.let { key = it.trim(); status = null } })
            if (hasKey) PadButton(stringResource(R.string.st_sgdb_remove), { scope.launch { removeKey(app); onClose() } })
            PadButton(stringResource(R.string.cancel), onClose)
            PadButton(stringResource(if (checking) R.string.st_sgdb_checking else R.string.st_sgdb_save), { if (key.isNotBlank() && !checking) save() })
        }
    }
}

/**
 * Checks [key] and stores it when SteamGridDB accepts it or cannot be reached; returns the text to show under the
 * field, or `null` when the key was stored.
 */
private suspend fun saveKey(app: AppViewModel, key: String): Int? {
    val check = app.zl.core.call { it.checkSteamgriddbKey(key) }
    if (check == KeyCheck.REFUSED) return R.string.msg_sgdb_key_refused
    return try {
        app.zl.core.call { it.setSteamgriddbKey(key) }
        app.message = UiMessage(if (check == KeyCheck.VALID) R.string.msg_sgdb_key_saved else R.string.msg_sgdb_key_saved_unchecked)
        app.settings.reload()
        null
    } catch (_: CoreException) {
        R.string.msg_sgdb_key_malformed
    }
}

/** Forgets the stored key. */
private suspend fun removeKey(app: AppViewModel) {
    try {
        app.zl.core.call { it.setSteamgriddbKey(null) }
        app.settings.reload()
    } catch (e: CoreException) {
        app.message = e.toMessage()
    }
}
