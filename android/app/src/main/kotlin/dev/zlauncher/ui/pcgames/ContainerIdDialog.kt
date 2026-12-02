package dev.zlauncher.ui.pcgames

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
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme

/** Width of the editor. */
private val DIALOG_WIDTH = 480.dp

/** Most digits a container number takes: the client's ids are small, this only stops the field from running away. */
const val MAX_CONTAINER_DIGITS = 6

/** The container number a text stands for: its digits only, `null` when there are none. */
fun parseContainerId(text: String): Long? = text.filter(Char::isDigit).take(MAX_CONTAINER_DIGITS).toLongOrNull()

/**
 * Types the number of the container of [clientName] that runs the games (WinNative, Winlator): the number the client
 * shows for it, which the launcher cannot read. [onSave] gets the number, or `null` to clear it; [onClose] cancels.
 */
@Composable
fun ContainerIdDialog(clientName: String, initial: Long?, onSave: (Long?) -> Unit, onClose: () -> Unit) {
    val theme = LocalZTheme.current
    var text by remember { mutableStateOf(initial?.toString().orEmpty()) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    PodDialog(stringResource(R.string.pc_container_dialog_title, clientName), onClose, maxWidth = DIALOG_WIDTH) {
        Text(stringResource(R.string.pc_container_dialog_help), color = theme.textSecondary, fontSize = 14.sp)
        OutlinedTextField(
            text,
            { text = it.filter(Char::isDigit).take(MAX_CONTAINER_DIGITS) },
            Modifier.fillMaxWidth().focusRequester(first),
            singleLine = true,
            label = { Text(stringResource(R.string.pc_container_dialog_label)) },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            PadButton(stringResource(R.string.cancel), onClose)
            PadButton(stringResource(R.string.pc_container_save), { onSave(parseContainerId(text)) })
        }
    }
}
