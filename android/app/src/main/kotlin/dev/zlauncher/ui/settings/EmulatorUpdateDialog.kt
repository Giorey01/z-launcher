package dev.zlauncher.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ApkDownloadException
import dev.zlauncher.core.nativecore.EmulatorUpdate
import dev.zlauncher.core.nativecore.UpdateState
import dev.zlauncher.emulators.EmulatorUpdates
import dev.zlauncher.emulators.UpdateNotice
import dev.zlauncher.pods.formatFileSize
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme

/** Width of the dialog. */
private val DIALOG_WIDTH = 560.dp

/** The text a notice shows under the details. */
@Composable
private fun noticeText(notice: UpdateNotice): String = when (notice) {
    UpdateNotice.NeedsPermission -> stringResource(R.string.st_emu_n_permission)
    UpdateNotice.Installed -> stringResource(R.string.st_emu_n_installed)
    UpdateNotice.InstallCancelled -> stringResource(R.string.st_emu_n_cancelled)
    UpdateNotice.SignatureMismatch -> stringResource(R.string.st_emu_n_signature)
    UpdateNotice.InstallFailed -> stringResource(R.string.st_emu_n_failed)
    is UpdateNotice.DownloadFailed -> when (val e = notice.error) {
        is ApkDownloadException.ChecksumMismatch -> stringResource(R.string.st_emu_n_checksum)
        is ApkDownloadException.Status -> stringResource(R.string.st_emu_n_status, e.code.toInt())
        is ApkDownloadException.NoRelease -> stringResource(updateProblemRes(e.problem))
        is ApkDownloadException.Io -> stringResource(R.string.st_emu_n_io)
        else -> stringResource(R.string.st_emu_n_network)
    }
}

/**
 * The dialog of one emulator: installed and latest version, date, size, the first part of the release notes and
 * the Update or Install button. It is drawn in the screen's own window like the other pad dialogs, so the D-pad
 * reaches it, and B closes it (stopping a download, which resumes next time).
 */
@Composable
fun EmulatorUpdateDialog(updates: EmulatorUpdates, item: EmulatorUpdate) {
    val theme = LocalZTheme.current
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val busy = updates.transfer != null || updates.installing
    PodDialog(item.name, { updates.close() }, maxWidth = DIALOG_WIDTH) {
        Details(item)
        item.latest?.changelog?.let { Text(it, color = theme.textSecondary, fontSize = 13.sp, maxLines = CHANGELOG_LINES) }
        updates.transfer?.let { Progress(it.done, it.total) }
        if (updates.installing) Text(stringResource(R.string.st_emu_installing), color = theme.accentStart, fontSize = 14.sp)
        updates.notice?.let { Text(noticeText(it), color = theme.accentStart, fontSize = 14.sp) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            PadButton(stringResource(R.string.st_emu_close), { updates.close() })
            if (item.latest != null && item.state != UpdateState.UP_TO_DATE) {
                val label = if (item.state == UpdateState.NOT_INSTALLED) R.string.st_emu_act_install else R.string.st_emu_act_update
                PadButton(stringResource(label), { if (!busy) updates.install(item) }, Modifier.focusRequester(first))
            }
        }
    }
}

/** Lines of the release notes shown. */
private const val CHANGELOG_LINES = 8

/** The facts of the emulator: versions, date, size, how far the source is trusted. */
@Composable
private fun Details(item: EmulatorUpdate) {
    val theme = LocalZTheme.current
    val latest = item.latest
    val lines = buildList {
        item.installedVersion?.let { add(stringResource(R.string.st_emu_d_installed, it)) }
        latest?.let { add(stringResource(R.string.st_emu_d_latest, it.version)) }
        latest?.published?.let { add(stringResource(R.string.st_emu_d_date, it)) }
        latest?.size?.let { add(stringResource(R.string.st_emu_d_size, formatFileSize(it.toLong()))) }
        if (latest?.sha256 != null) add(stringResource(R.string.st_emu_d_checksum))
        if (item.verified) add(stringResource(R.string.st_emu_d_verified))
        item.problem?.let { add(stringResource(updateProblemRes(it))) }
        item.note?.let { add(it) }
    }
    lines.forEach { Text(it, color = theme.textPrimary, fontSize = 14.sp) }
}

/** The download bar as text: percent when the size is known, else the bytes. */
@Composable
private fun Progress(done: Long, total: Long?) {
    val text = if (total != null && total > 0) {
        stringResource(R.string.st_emu_downloading_pct, (done * PERCENT / total).toInt())
    } else {
        stringResource(R.string.st_emu_downloading_bytes, formatFileSize(done))
    }
    Text(text, color = LocalZTheme.current.accentStart, fontSize = 14.sp)
}

/** One hundred percent. */
private const val PERCENT = 100
