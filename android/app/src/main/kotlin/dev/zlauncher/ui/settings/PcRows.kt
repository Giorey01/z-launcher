package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.SportsEsports
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.nav.AppViewModel

/**
 * The rows of the PC page (`docs/spec/pc-games.md`): adding a game from an exe, the client that runs the games that are
 * not from Steam, the folder each client keeps its games in, and whether adding copies the folder instead of moving it.
 */
class PcRows(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The rows of the page. */
    fun page(): List<SettingRow> {
        val data = model.data
        val rows = mutableListOf(addRow())
        if (data.pcClients.isEmpty()) {
            rows += SettingRow("pc_no_client", Icons.Rounded.Info, s(R.string.st_pc_no_client), s(R.string.st_pc_no_client_sub))
        } else {
            rows += defaultClientRow(data.pcClients, data.pcDefaultClient)
            rows += data.pcClients.map(::storageRow)
        }
        rows += copyRow(data.pcCopy)
        return rows
    }

    /** "Add a game": opens the file browser on the gamepad, the same as the tile of the PC folder. */
    private fun addRow() = SettingRow(
        "pc_add", Icons.Rounded.Add, s(R.string.pc_add_game), s(R.string.st_pc_add_sub), Control.Chevron,
        onActivate = { app.pcAdd.start() },
    )

    /** The client games that are not from Steam go to when none is chosen; the first option is none. */
    private fun defaultClientRow(clients: List<PcClient>, default: String?): SettingRow {
        val ids = listOf<String?>(null) + clients.map { it.id }
        val names = listOf(s(R.string.st_pc_default_none)) + clients.map { it.name }
        val control = Control.Dropdown(names, ids.indexOf(default).coerceAtLeast(0)) { i ->
            model.change { it.setPcDefaultClient(ids[i]) }
        }
        return SettingRow("pc_default", Icons.Rounded.SportsEsports, s(R.string.st_pc_default), s(R.string.st_pc_default_sub), control)
    }

    /** The folder [client] keeps its games in: A picks it, Y clears it. */
    private fun storageRow(client: PcClient): SettingRow {
        val where = client.storage ?: s(R.string.st_pc_storage_unset)
        val note = s(R.string.st_pc_storage_sub, client.name)
        return SettingRow(
            "pc_storage:${client.id}", Icons.Rounded.Folder, s(R.string.st_pc_storage, client.name), "$where\n$note", Control.Chevron,
            onSecondary = client.storage?.let { { model.change { core -> core.setPcStorage(client.id, null) } } },
            onActivate = { app.pcAdd.startStorage(client.id, client.name) },
        )
    }

    /** Whether adding a game copies its folder, which keeps the original where it is, instead of moving it. */
    private fun copyRow(on: Boolean) = SettingRow(
        "pc_copy", Icons.Rounded.ContentCopy, s(R.string.st_pc_copy), s(R.string.st_pc_copy_sub),
        Control.Switch(on) { v -> model.change { it.setPcCopyInsteadOfMove(v) } },
    )
}
