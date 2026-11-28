package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Timer
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.EmulatorUpdate
import dev.zlauncher.core.nativecore.UpdateProblem
import dev.zlauncher.core.nativecore.UpdateState

/** The text of a problem that kept a state from being a plain answer. */
fun updateProblemRes(problem: UpdateProblem): Int = when (problem) {
    UpdateProblem.NOT_CHECKED -> R.string.st_emu_p_not_checked
    UpdateProblem.VERSION_UNREADABLE -> R.string.st_emu_p_version
    UpdateProblem.NETWORK -> R.string.st_emu_p_network
    UpdateProblem.RATE_LIMITED -> R.string.st_emu_p_rate
    UpdateProblem.NOT_FOUND -> R.string.st_emu_p_not_found
    UpdateProblem.BAD_RESPONSE -> R.string.st_emu_p_bad_response
    UpdateProblem.NO_ASSET -> R.string.st_emu_p_no_asset
    UpdateProblem.BAD_SOURCE -> R.string.st_emu_p_bad_source
}

/**
 * The emulator manager's rows (RF-12): the entry on the Emulators page, with the number of updates, and the
 * Updates page: check now, the daily check, then one row per emulator that has an official release source. A or
 * Y on an emulator opens its dialog.
 */
class EmulatorUpdateRows(private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The row of the Emulators page that opens the Updates page. */
    fun entry(): SettingRow {
        val count = model.updates.available
        return SettingRow(
            "emu_updates",
            Icons.Rounded.Download,
            s(R.string.st_emu_updates),
            if (count == 0) s(R.string.st_emu_updates_sub) else context.resources.getQuantityString(R.plurals.st_emu_updates_count, count, count),
            Control.Chevron,
            onActivate = { model.push(Page.EmulatorUpdates) }
        )
    }

    /** The page: the two actions, then the emulators. */
    fun page(): List<SettingRow> {
        val updates = model.updates
        val head = listOf(
            SettingRow(
                "emu_check",
                Icons.Rounded.Refresh,
                s(R.string.st_emu_check),
                s(if (updates.checking) R.string.st_emu_checking else R.string.st_emu_check_sub),
                onActivate = updates::checkNow
            ),
            SettingRow(
                "emu_auto",
                Icons.Rounded.Timer,
                s(R.string.st_emu_auto),
                s(R.string.st_emu_auto_sub),
                Control.Switch(updates.autoCheck, updates::turnAutoCheck)
            ),
        )
        return head + updates.items.map(::row)
    }

    /** The row of one emulator: the versions as the subtitle and what A does as the value. */
    private fun row(item: EmulatorUpdate): SettingRow = SettingRow(
        "u:${item.emulatorId}",
        Icons.Rounded.Download,
        item.name,
        subtitle(item),
        Control.Value(action(item)),
        onActivate = { model.updates.open(item.emulatorId) }
    )

    /** What A does on the emulator. */
    private fun action(item: EmulatorUpdate): String = s(
        when (item.state) {
            UpdateState.UPDATE_AVAILABLE -> R.string.st_emu_act_update
            UpdateState.NOT_INSTALLED -> R.string.st_emu_act_install
            UpdateState.UP_TO_DATE -> R.string.st_emu_act_ok
            UpdateState.UNKNOWN, UpdateState.SOURCE_ERROR -> R.string.st_emu_act_details
        }
    )

    /** The versions of the emulator, or what went wrong. */
    private fun subtitle(item: EmulatorUpdate): String {
        val latest = item.latest?.version
        val installed = item.installedVersion.orEmpty()
        return when {
            item.state == UpdateState.SOURCE_ERROR || (latest == null && item.problem != null) ->
                s(updateProblemRes(item.problem ?: UpdateProblem.BAD_RESPONSE))
            item.state == UpdateState.NOT_INSTALLED -> s(R.string.st_emu_row_install, latest.orEmpty())
            item.state == UpdateState.UPDATE_AVAILABLE -> s(R.string.st_emu_row_update, installed, latest.orEmpty())
            item.state == UpdateState.UP_TO_DATE -> s(R.string.st_emu_row_ok, installed)
            else -> s(R.string.st_emu_row_unknown, installed, latest.orEmpty())
        }
    }
}
