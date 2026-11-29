package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Inventory2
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
            for (client in data.pcClients) {
                rows += if (client.needsClientId) clientIdRow(client) else storageRow(client)
                if (client.needsContainer) rows += listOf(containerRow(client), drivesRow(client))
            }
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
        val base = s(if (client.needsContainer) R.string.st_pc_storage_drives_sub else R.string.st_pc_storage_sub, client.name)
        val note = when {
            client.storageHint != null -> "${s(R.string.st_pc_storage_scan_sub, client.name)}\n${s(R.string.st_pc_storage_hint, client.storageHint!!)}"
            else -> base
        }
        return SettingRow(
            "pc_storage:${client.id}", Icons.Rounded.Folder, s(R.string.st_pc_storage, client.name), "$where\n$note", Control.Chevron,
            onSecondary = client.storage?.let { { model.change { core -> core.setPcStorage(client.id, null) } } },
            onActivate = { app.pcAdd.startStorage(client.id, client.name) },
        )
    }

    /** A client whose games are added in the client itself: there is nothing to set, the id is asked for each game. */
    private fun clientIdRow(client: PcClient) = SettingRow(
        "pc_client_id:${client.id}", Icons.Rounded.Info, s(R.string.st_pc_client_id, client.name), s(R.string.st_pc_client_id_sub, client.name),
    )

    /** The container [client] runs its games in: A types the number, Y clears it. */
    private fun containerRow(client: PcClient): SettingRow {
        val value = client.container?.let { s(R.string.st_pc_container_value, it) } ?: s(R.string.st_pc_container_unset)
        return SettingRow(
            "pc_container:${client.id}", Icons.Rounded.Inventory2, s(R.string.st_pc_container, client.name),
            "$value\n${s(R.string.st_pc_container_sub)}", Control.Chevron,
            onSecondary = client.container?.let { { model.change { core -> core.setPcContainer(client.id, null) } } },
            onActivate = { model.pcContainerFor = client },
        )
    }

    /** The drives of [client]: the folders a game must be in for the client to see it. */
    private fun drivesRow(client: PcClient): SettingRow {
        val drives = client.drives.joinToString("\n") { "${it.letter}: ${it.root}" }
        return SettingRow(
            "pc_drives:${client.id}", Icons.Rounded.Info, s(R.string.st_pc_drives, client.name),
            "$drives\n${s(R.string.st_pc_drives_sub)}",
        )
    }

    /** Whether adding a game copies its folder, which keeps the original where it is, instead of moving it. */
    private fun copyRow(on: Boolean) = SettingRow(
        "pc_copy", Icons.Rounded.ContentCopy, s(R.string.st_pc_copy), s(R.string.st_pc_copy_sub),
        Control.Switch(on) { v -> model.change { it.setPcCopyInsteadOfMove(v) } },
    )
}
