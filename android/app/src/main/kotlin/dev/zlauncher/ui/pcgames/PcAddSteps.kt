package dev.zlauncher.ui.pcgames

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowUpward
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Inventory2
import androidx.compose.material.icons.rounded.SportsEsports
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.pcgames.PcRefusalAction
import dev.zlauncher.pcgames.PcStep
import dev.zlauncher.pcgames.pcRefusalAction
import dev.zlauncher.pcgames.pcRefusalMessage
import dev.zlauncher.ui.input.GamepadKeyboard
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.pods.DialogButtons
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.text
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember

/** Longest title typed: the core cuts it to its own limit, this only stops the field from running away. */
private const val MAX_TITLE = 80

/** Height of a row of the browser and of the form. */
private val ROW_HEIGHT = 64.dp

/** The shape of the box that shows the title being typed. */
private val TITLE_BOX = RoundedCornerShape(10.dp)

/** One row of the browser or of the form: an icon, a title and an optional smaller line; A runs [onClick]. */
@Composable
internal fun BrowserRow(icon: ImageVector, title: String, subtitle: String?, modifier: Modifier, onClick: () -> Unit) {
    val theme = LocalZTheme.current
    PadTile(onClick, modifier.fillMaxWidth().heightIn(min = ROW_HEIGHT)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(icon, null, Modifier.padding(end = 14.dp), tint = theme.accentStart)
            Column(Modifier.weight(1f)) {
                Text(title, color = theme.textPrimary, fontSize = 17.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                subtitle?.let { Text(it, color = theme.textSecondary, fontSize = 13.sp, maxLines = 2, overflow = TextOverflow.Ellipsis) }
            }
        }
    }
}

/** The last look before adding: the title, the folder, the client, and the button that adds. */
@Composable
internal fun ConfirmGame(app: AppViewModel, form: PcStep.Confirm) {
    if (form.typing) {
        TypeTitle(app, form)
        return
    }
    val flow = app.pcAdd
    val memory = app.memory("pcconfirm")
    val client = form.clients.firstOrNull { it.id == form.client }
    Text(form.exe ?: form.folder, color = LocalZTheme.current.textSecondary, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    BrowserRow(Icons.Rounded.Edit, stringResource(R.string.pc_confirm_title), form.title, memory.track("title")) { flow.typing(true) }
    if (flow.canGoUp(flow.roots)) {
        val sub = stringResource(R.string.pc_confirm_folder_sub, form.folder)
        BrowserRow(Icons.Rounded.ArrowUpward, stringResource(R.string.pc_confirm_folder), sub, memory.track("folder")) {
            flow.useParentFolder(flow.roots)
        }
    } else {
        Text(stringResource(R.string.pc_confirm_folder_is, form.folder), color = LocalZTheme.current.textSecondary, fontSize = 13.sp)
    }
    val clientText = client?.name ?: stringResource(R.string.pc_client_none)
    BrowserRow(Icons.Rounded.SportsEsports, stringResource(R.string.pc_confirm_client), clientText, memory.track("client")) { flow.nextClient() }
    if (client?.needsContainer == true) ContainerRow(app, form, client.name, memory.track("container"))
    PadButton(stringResource(R.string.pc_add_action), flow::confirm, Modifier.fillMaxWidth().then(memory.track("add")))
    LaunchedEffect(form.folder, form.exe) { memory.requesterOf("add").requestSoon() }
}

/** The container the game will run in: the number, or that none is set; A types it. */
@Composable
private fun ContainerRow(app: AppViewModel, form: PcStep.Confirm, clientName: String, modifier: Modifier) {
    val text = form.container?.let { stringResource(R.string.pc_confirm_container_value, it) } ?: stringResource(R.string.pc_confirm_container_none)
    BrowserRow(Icons.Rounded.Inventory2, stringResource(R.string.pc_confirm_container), text, modifier) { app.pcAdd.editContainer(true) }
    if (form.editingContainer) {
        ContainerIdDialog(clientName, form.container, { app.pcAdd.setContainer(it) }, { app.pcAdd.editContainer(false) })
    }
}

/** The title typed with the on-screen keyboard, in a box above it (as the name of a folder is). */
@Composable
private fun TypeTitle(app: AppViewModel, form: PcStep.Confirm) {
    val theme = LocalZTheme.current
    ZPanel(Modifier.fillMaxWidth().height(52.dp), TITLE_BOX, elevation = 2.dp) {
        Row(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.Folder, null, Modifier.padding(end = 10.dp), tint = theme.accentStart)
            Text(form.title, color = theme.textPrimary, fontSize = 16.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        GamepadKeyboard(
            query = form.title,
            onQueryChange = { app.pcAdd.setTitle(it.take(MAX_TITLE)) },
            onConfirm = { app.pcAdd.typing(false) },
            onClose = { app.pcAdd.typing(false) },
        )
    }
}

/** The core is copying or registering: an endless bar, and how many files the rescan has seen once it gets there. */
@Composable
internal fun Working(step: PcStep.Working) {
    val theme = LocalZTheme.current
    Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
        Text(stringResource(R.string.pc_working), color = theme.textPrimary, fontSize = 20.sp)
        Text(stringResource(R.string.pc_working_sub), color = theme.textSecondary, fontSize = 14.sp, modifier = Modifier.padding(vertical = 10.dp))
        LinearProgressIndicator(Modifier.fillMaxWidth(WORKING_BAR), color = theme.accentStart)
        if (step.seen > 0) {
            Text(stringResource(R.string.pc_working_files, step.seen), color = theme.textSecondary, fontSize = 13.sp, modifier = Modifier.padding(top = 8.dp))
        }
    }
}

/** Share of the width the progress bar takes. */
private const val WORKING_BAR = 0.6f

/** What the core refused, in words, with the one button that fixes it when there is one (settings, the game). */
@Composable
internal fun RefusedDialog(app: AppViewModel, step: PcStep.Refused) {
    val flow = app.pcAdd
    val theme = LocalZTheme.current
    PodDialog(stringResource(R.string.pc_refused_title), flow::dismissRefusal) {
        Text(pcRefusalMessage(step.code).text(), color = theme.textPrimary, fontSize = 15.sp)
        when (pcRefusalAction(step.code)) {
            PcRefusalAction.OPEN_SETTINGS -> DialogButtons(stringResource(R.string.pc_open_settings), flow::act, flow::dismissRefusal)
            PcRefusalAction.OPEN_GAME -> DialogButtons(stringResource(R.string.pc_open_game), flow::act, flow::dismissRefusal)
            PcRefusalAction.REQUEST_SHIZUKU -> DialogButtons(stringResource(R.string.saves_request_shizuku), flow::act, flow::dismissRefusal)
            PcRefusalAction.OPEN_SHIZUKU -> DialogButtons(stringResource(R.string.saves_open_shizuku), flow::act, flow::dismissRefusal)
            else -> OkButton(flow::dismissRefusal)
        }
    }
}

/** A single focused "OK", for a dialog that only informs. */
@Composable
private fun OkButton(onClick: () -> Unit) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestSoon() }
    PadButton(stringResource(R.string.st_backup_ok), onClick, Modifier.fillMaxWidth().focusRequester(focus))
}
