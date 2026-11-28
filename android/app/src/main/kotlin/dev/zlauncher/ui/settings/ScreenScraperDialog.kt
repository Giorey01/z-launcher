package dev.zlauncher.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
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
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.AccountCheck
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/** Width of the editor. */
private val DIALOG_WIDTH = 560.dp

/**
 * The ScreenScraper account editor: the user name and the password (never shown back; left empty it keeps the stored
 * one). Saving checks the account with ScreenScraper and stores it unless ScreenScraper refuses it; if ScreenScraper
 * cannot be reached the account is stored unchecked. The first field has the focus when the dialog opens, Next on the
 * pad or keyboard moves to the password, and the buttons are reachable with the directional pad; B (back) closes
 * only this dialog, through the settings' `closeEditor`.
 */
@Composable
fun ScreenScraperDialog(app: AppViewModel, onClose: () -> Unit) {
    val theme = LocalZTheme.current
    val scope = rememberCoroutineScope()
    val stored = app.settings.data.screenScraper
    var user by remember { mutableStateOf(stored.user.orEmpty()) }
    var password by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<Int?>(null) }
    var checking by remember { mutableStateOf(false) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val canSave = user.isNotBlank() && (stored.user != null || password.isNotBlank()) && !checking
    val save: () -> Unit = {
        if (canSave) {
            checking = true
            scope.launch {
                status = saveAccount(app, user.trim(), password.trim().ifEmpty { null })
                checking = false
                if (status == null) onClose()
            }
        }
    }
    PodDialog(stringResource(R.string.st_ss_title), onClose, maxWidth = DIALOG_WIDTH) {
        Text(stringResource(R.string.st_ss_help), color = theme.textSecondary, fontSize = 14.sp)
        Fields(user, password, stored.user != null, first, save) { u, p -> user = u; password = p; status = null }
        status?.let { Text(stringResource(it), color = theme.accentStart, fontSize = 14.sp) }
        Buttons(stored.user != null, checking, save, onClose) { scope.launch { removeAccount(app); onClose() } }
    }
}

/** The user name field (it takes the focus first) and the password field; [onEdit] gets both values after a change. */
@Composable
private fun Fields(
    user: String,
    password: String,
    hasStored: Boolean,
    first: FocusRequester,
    onDone: () -> Unit,
    onEdit: (String, String) -> Unit,
) {
    OutlinedTextField(
        user,
        { onEdit(it, password) },
        Modifier.fillMaxWidth().focusRequester(first),
        singleLine = true,
        label = { Text(stringResource(R.string.st_ss_user_label)) },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Text, imeAction = ImeAction.Next),
    )
    OutlinedTextField(
        password,
        { onEdit(user, it) },
        Modifier.fillMaxWidth(),
        singleLine = true,
        label = { Text(stringResource(if (hasStored) R.string.st_ss_pass_label_set else R.string.st_ss_pass_label)) },
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
    )
}

/** Remove (when an account is stored), Cancel and Save: pad buttons, so the directional pad reaches each one. */
@Composable
private fun Buttons(hasStored: Boolean, checking: Boolean, onSave: () -> Unit, onClose: () -> Unit, onRemove: () -> Unit) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
        if (hasStored) PadButton(stringResource(R.string.st_sgdb_remove), onRemove)
        PadButton(stringResource(R.string.cancel), onClose)
        PadButton(stringResource(if (checking) R.string.st_sgdb_checking else R.string.st_sgdb_save), onSave)
    }
}

/**
 * Checks the account and stores it unless ScreenScraper refuses it; returns the text to show under the fields, or
 * `null` when the account was stored. [password] `null` keeps the stored one.
 */
private suspend fun saveAccount(app: AppViewModel, user: String, password: String?): Int? {
    val check = app.zl.core.call { it.checkScreenscraperAccount(user, password) }
    return when (check) {
        AccountCheck.REFUSED -> R.string.msg_ss_refused
        AccountCheck.UNAVAILABLE -> R.string.msg_ss_unavailable
        AccountCheck.VALID, AccountCheck.OFFLINE -> storeAccount(app, user, password, check == AccountCheck.VALID)
    }
}

/** Stores the account the check did not refuse; returns the text to show, or `null` when it was stored. */
private suspend fun storeAccount(app: AppViewModel, user: String, password: String?, checked: Boolean): Int? {
    return try {
        app.zl.core.call { it.setScreenscraperAccount(user, password) }
        app.message = UiMessage(if (checked) R.string.msg_ss_saved else R.string.msg_ss_saved_unchecked)
        app.settings.reload()
        null
    } catch (_: CoreException) {
        R.string.msg_ss_malformed
    }
}

/** Forgets the stored account. */
private suspend fun removeAccount(app: AppViewModel) {
    try {
        app.zl.core.call { it.setScreenscraperAccount(null, null) }
        app.settings.reload()
    } catch (e: CoreException) {
        app.message = e.toMessage()
    }
}
