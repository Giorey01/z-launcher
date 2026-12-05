package dev.zlauncher.ui.settings

import android.content.Context
import android.os.Environment
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CloudDownload
import dev.zlauncher.R
import dev.zlauncher.core.NewArt
import dev.zlauncher.core.nativecore.ClientImport
import dev.zlauncher.core.nativecore.ClientImportProblem
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.storage.Storage

/**
 * The row that brings in the Steam games installed in a client's own library (DroidDeck): the core reads the client's
 * app manifests on the internal storage and on every card, through Shizuku, and adds each installed game to the Steam
 * folder, tied to the client (`docs/spec/pc-games.md` §3.7).
 */
class ClientLibraryRow(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The row for [client]; A runs the import, the subtitle shows its result. */
    fun row(client: PcClient): SettingRow {
        val id = "pc_client_games:${client.id}"
        val message = model.result?.takeIf { model.resultRow == id }
        val subtitle = when {
            model.resultRowRunning == id -> s(R.string.st_working)
            message != null -> formatUiMessage(context, message)
            else -> s(R.string.st_pc_client_games_sub, client.name)
        }
        return SettingRow(
            id, Icons.Rounded.CloudDownload, s(R.string.st_pc_client_games, client.name), subtitle, Control.Chevron,
            onActivate = { import(id, client.id) },
        )
    }

    /** Runs the import of [clientId] on every volume, unless another job is running. */
    private fun import(rowId: String, clientId: String) {
        if (model.busy) return
        val volumes = listOf(Environment.getExternalStorageDirectory().absolutePath) + Storage.removableVolumes(context)
        model.work(rowId) {
            val since = NewArt.now()
            val report = app.zl.core.call { it.importClientGames(clientId, volumes, QuietImportScan) }
            // The new games get their art, store details and times in the background, as after a scan.
            NewArt.afterScan(app.zl, since, report.added) { app.resumeTick++ }
            report.toMessage()
        }
    }
}

/** What an import from a client says: why nothing was read, or how many games came in. */
fun ClientImport.toMessage(): UiMessage = when (problem) {
    ClientImportProblem.NO_LIBRARY -> UiMessage(R.string.msg_client_games_no_library)
    ClientImportProblem.UNREACHABLE -> UiMessage(R.string.msg_client_games_unreachable)
    ClientImportProblem.NOT_FOUND -> UiMessage(R.string.msg_client_games_not_found)
    null -> UiMessage(
        R.string.msg_client_games_imported,
        listOf(added.toString(), present.toString(), downloading.toString()),
    )
}
