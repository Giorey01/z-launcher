package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Inventory2
import androidx.compose.material.icons.rounded.SportsEsports
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.SdCard
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.saves.shizuku.openShizukuApp
import dev.zlauncher.storage.Storage
import java.io.File
import kotlinx.coroutines.launch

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
                if (client.hasSteamLibrary) rows += ClientLibraryRow(app, model, context).row(client)
                if (client.defaultStorage != null) rows += defaultStorageRows(client)
                if (client.needsContainer) rows += listOf(containerRow(client), drivesRow(client))
            }
            if (data.pcClients.any { it.storageRestricted || it.defaultStorage != null || it.hasSteamLibrary }) rows += shizukuRow()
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
        val restricted = if (client.storageRestricted) "\n${s(R.string.st_pc_storage_restricted)}" else ""
        val note = when {
            client.storageHint != null -> "${s(R.string.st_pc_storage_scan_sub, client.name)}\n${s(R.string.st_pc_storage_hint, client.storageHint!!)}"
            else -> base
        }
        return SettingRow(
            "pc_storage:${client.id}", Icons.Rounded.Folder, s(R.string.st_pc_storage, client.name), "$where\n$note$restricted", Control.Chevron,
            onSecondary = client.storage?.let { { model.change { core -> core.setPcStorage(client.id, null) } } },
            onActivate = { app.pcAdd.startStorage(client.id, client.name) },
        )
    }

    /**
     * One row for each removable volume (memory card, USB drive) to use the default games folder [client] keeps there: A fills
     * the games folder with it, the core builds the path from the data (`pc_import.default_storage`). Without a volume, a note.
     */
    private fun defaultStorageRows(client: PcClient): List<SettingRow> {
        val volumes = Storage.removableVolumes(context)
        if (volumes.isEmpty()) {
            return listOf(
                SettingRow(
                    "pc_default_storage_none:${client.id}", Icons.Rounded.Info, s(R.string.st_pc_default_storage_none),
                    s(R.string.st_pc_default_storage_none_sub, client.name),
                ),
            )
        }
        return volumes.map { volume ->
            SettingRow(
                "pc_default_storage:${client.id}:$volume", Icons.Rounded.SdCard,
                s(R.string.st_pc_default_storage, client.name, File(volume).name),
                "$volume\n${s(R.string.st_pc_default_storage_sub, client.name)}", Control.Chevron,
                onActivate = { useDefaultStorage(client, volume) },
            )
        }
    }

    /** Sets the games folder of [client] to its default on [volume] (the core builds the path) and says which. */
    private fun useDefaultStorage(client: PcClient, volume: String) {
        app.viewModelScope.launch {
            try {
                val path = app.zl.core.call { core ->
                    core.pcDefaultStorages(client.id, listOf(volume)).firstOrNull()?.also { core.setPcStorage(client.id, it) }
                }
                if (path != null) app.message = UiMessage(R.string.msg_pc_storage_set, listOf(path))
                model.reload()
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** Shizuku's state, for a games folder inside `Android/data`: A allows the launcher to use it, or opens it. */
    private fun shizukuRow(): SettingRow {
        val state = app.zl.shizuku.state()
        val text = when (state) {
            ShizukuState.READY -> R.string.st_pc_shizuku_ready
            ShizukuState.NO_PERMISSION -> R.string.st_pc_shizuku_no_permission
            ShizukuState.NOT_RUNNING -> R.string.st_pc_shizuku_not_running
            ShizukuState.NOT_INSTALLED -> R.string.st_pc_shizuku_not_installed
        }
        val action: (() -> Unit)? = when (state) {
            ShizukuState.READY -> null
            ShizukuState.NO_PERMISSION -> { { app.zl.shizuku.requestPermission { model.reload() } } }
            else -> { { openShizukuApp(context) } }
        }
        return SettingRow(
            "pc_shizuku", Icons.Rounded.Security, s(R.string.st_pc_shizuku), s(text),
            if (action == null) Control.None else Control.Chevron, onActivate = action,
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
