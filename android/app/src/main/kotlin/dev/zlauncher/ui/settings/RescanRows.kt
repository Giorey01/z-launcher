package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SportsEsports
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.PlatformEntry
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.scanConsole

/**
 * The scan of one console: a row in Library & data that opens a page with one row per console of the Home. A on a
 * console scans its folders alone (under any of their names), so a new game shows up without reading the whole
 * library; the row then says what was found.
 */
class RescanRows(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** The text of the string [id] with [args]. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The row of Library & data that opens the page. */
    fun entry() = SettingRow(
        "rescan_console",
        Icons.Rounded.SportsEsports,
        s(R.string.st_rescan_console),
        s(R.string.st_rescan_console_sub),
        Control.Chevron,
        onActivate = { model.push(Page.RescanConsoles) },
    )

    /** One row per console, with its number of games or the result of its last scan. */
    fun page(): List<SettingRow> = model.data.consoles.map(::consoleRow)

    /** The row of [console]. */
    private fun consoleRow(console: PlatformEntry): SettingRow {
        val id = "rescan:" + console.id
        val result = model.result?.takeIf { model.resultRow == id }?.let { formatUiMessage(context, it) }
        return SettingRow(
            id,
            Icons.Rounded.Refresh,
            console.name,
            result ?: context.resources.getQuantityString(R.plurals.st_console_games, console.games.toInt(), console.games.toInt()),
            onActivate = { scan(id, console) },
        )
    }

    /** Scans [console] and puts what was found under its row. */
    private fun scan(rowId: String, console: PlatformEntry) {
        if (model.busy) return
        model.work(rowId) { app.scanConsole(console.id) }
    }
}
