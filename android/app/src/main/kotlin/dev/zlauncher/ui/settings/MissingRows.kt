package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.HourglassEmpty
import androidx.compose.material.icons.rounded.SportsEsports
import androidx.compose.material.icons.automirrored.rounded.Undo
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage

/**
 * The "Missing games" page (RF-03): the games a scan no longer found, grouped by console. A or Y on a game takes it out
 * of the library, "Remove all" takes them all out and "Keep waiting" goes back leaving them (they return by
 * themselves when their files do). Only library rows are removed, never files.
 */
class MissingRows(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The row of the Library page that opens this one: how many games are missing. */
    fun entry(): SettingRow {
        val count = model.data.missingGames.size
        return SettingRow(
            "missing",
            Icons.Rounded.HourglassEmpty,
            s(R.string.st_missing_games),
            if (count == 0) s(R.string.st_missing_none) else s(R.string.st_missing_games_count, count),
            Control.Chevron,
            onActivate = { model.push(Page.MissingGames) }
        )
    }

    /** The page: the two actions, then each console's header followed by its games. */
    fun page(): List<SettingRow> {
        val games = model.data.missingGames
        if (games.isEmpty()) return listOf(keepRow(R.string.st_missing_none, null))
        val rows = mutableListOf(removeAllRow(games), keepRow(R.string.st_missing_keep, R.string.st_missing_keep_sub))
        games.groupBy { it.platformId }.values.forEach { group ->
            val console = group.first().platformName
            rows += SettingRow(
                "mh:${group.first().platformId}",
                Icons.Rounded.SportsEsports,
                s(R.string.st_missing_group, console, group.size)
            )
            group.forEach { rows += gameRow(it, console) }
        }
        return rows
    }

    /** "Remove all": every missing game leaves the library. */
    private fun removeAllRow(games: List<GameEntry>): SettingRow = SettingRow(
        "missing_all",
        Icons.Rounded.DeleteSweep,
        s(R.string.st_missing_remove_all),
        s(R.string.st_missing_remove_all_sub),
        onActivate = { remove(games.map { it.id }) }
    )

    /** "Keep waiting": back to the Library page with the games left as they are. */
    private fun keepRow(title: Int, subtitle: Int?): SettingRow = SettingRow(
        "missing_keep",
        Icons.AutoMirrored.Rounded.Undo,
        s(title),
        subtitle?.let { s(it) },
        onActivate = { model.pop() }
    )

    /** One missing game; A and Y both remove it. */
    private fun gameRow(game: GameEntry, console: String): SettingRow = SettingRow(
        "m:${game.id}",
        Icons.Rounded.SportsEsports,
        game.displayTitle,
        s(R.string.st_missing_game_hint, console),
        onSecondary = { remove(listOf(game.id)) },
        onActivate = { remove(listOf(game.id)) }
    )

    /** Removes [ids] from the library and says how many went; the page closes when nothing is left. */
    private fun remove(ids: List<Long>) {
        model.work("missing") {
            val removed = app.zl.core.call { it.removeMissingGames(ids) }
            if (model.data.missingGames.size <= ids.size) model.pop()
            UiMessage(R.string.msg_missing_removed, listOf(removed.toString()))
        }
    }
}
