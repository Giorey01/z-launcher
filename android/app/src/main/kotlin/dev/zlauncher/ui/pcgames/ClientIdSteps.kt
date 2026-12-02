package dev.zlauncher.ui.pcgames

import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.OpenInNew
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.launch.LaunchExecutor
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.pcgames.PcStep
import dev.zlauncher.pcgames.pcRefusalMessage
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.text
import dev.zlauncher.ui.theme.LocalZTheme
import java.io.File

/** Width of the editor. */
private val DIALOG_WIDTH = 480.dp

/** Most characters of an id the field takes: the core accepts 128 (`MAX_CLIENT_ID_CHARS`), this only stops the field from running away. */
const val MAX_CLIENT_ID_CHARS = 128

/** The client id a text stands for: no blanks (an id has none, and a pasted one often carries a newline), cut at [MAX_CLIENT_ID_CHARS]. */
fun parseClientId(text: String): String = text.filterNot(Char::isWhitespace).take(MAX_CLIENT_ID_CHARS)

/** The text on the clipboard, if any: what the client's copy button put there. */
private fun clipboardText(context: Context): String? {
    val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
    return clipboard?.primaryClip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(context)?.toString()
}

/**
 * The screen of a client that gives each game an id the launcher cannot read (GameHub Lite): what to do in the client, a
 * button that opens it, the id typed or pasted, and the button that adds the game once there is one.
 */
@Composable
internal fun NeedsClientId(app: AppViewModel, step: PcStep.NeedsId) {
    val theme = LocalZTheme.current
    val context = LocalContext.current
    val memory = app.memory("pcneedsid")
    val exeName = File(step.exe).name
    LazyColumn(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        item("help") {
            Text(stringResource(R.string.pc_id_title, step.clientName), color = theme.textPrimary, fontSize = 18.sp)
            Text(stringResource(R.string.pc_id_steps, step.clientName, exeName, step.exe), color = theme.textSecondary, fontSize = 14.sp)
        }
        item("open") {
            BrowserRow(Icons.Rounded.OpenInNew, stringResource(R.string.pc_id_open, step.clientName), null, memory.track("open")) {
                openClient(app, context, step)
            }
        }
        item("id") {
            val value = step.clientId.ifEmpty { stringResource(R.string.pc_id_unset) }
            BrowserRow(Icons.Rounded.Key, stringResource(R.string.pc_id_label), value, memory.track("id")) { app.pcAdd.editClientId(true) }
        }
        if (step.bad) item("bad") { Text(pcRefusalMessage("bad_client_id").text(), color = theme.accentStart, fontSize = 14.sp) }
        item("add") { PadButton(stringResource(R.string.pc_add_action), app.pcAdd::submitClientId, Modifier.fillMaxWidth().then(memory.track("add"))) }
    }
    LaunchedEffect(step.exe) { memory.requesterOf("open").requestSoon() }
    if (step.editing) {
        ClientIdDialog(step.clientName, step.clientId, { app.pcAdd.setClientId(it) }, { app.pcAdd.editClientId(false) })
    }
}

/** Opens the client's own screen, so the user can add the game there; says so in the message line when it cannot. */
private fun openClient(app: AppViewModel, context: Context, step: PcStep.NeedsId) {
    if (LaunchExecutor.launchApp(context, step.clientPackage) != null) {
        app.message = UiMessage(R.string.msg_pc_open_client_failed, listOf(step.clientName))
    }
}

/**
 * Types or pastes the id the client shows for the game ("Local Game ID" of GameHub Lite). [onSave] gets the id (an empty one
 * is left for the core to refuse); [onClose] cancels.
 */
@Composable
fun ClientIdDialog(clientName: String, initial: String, onSave: (String) -> Unit, onClose: () -> Unit) {
    val theme = LocalZTheme.current
    val context = LocalContext.current
    var text by remember { mutableStateOf(initial) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    PodDialog(stringResource(R.string.pc_id_dialog_title, clientName), onClose, maxWidth = DIALOG_WIDTH) {
        Text(stringResource(R.string.pc_id_dialog_help, clientName), color = theme.textSecondary, fontSize = 14.sp)
        OutlinedTextField(
            text,
            { text = parseClientId(it) },
            Modifier.fillMaxWidth().focusRequester(first),
            singleLine = true,
            label = { Text(stringResource(R.string.pc_id_label)) },
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            PadButton(stringResource(R.string.pc_id_paste), { clipboardText(context)?.let { text = parseClientId(it) } })
            PadButton(stringResource(R.string.cancel), onClose)
            PadButton(stringResource(R.string.pc_container_save), { onSave(text) })
        }
    }
}
