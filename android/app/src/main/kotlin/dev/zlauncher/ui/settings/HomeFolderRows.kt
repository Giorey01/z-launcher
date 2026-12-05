package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.History
import androidx.compose.material.icons.rounded.NewReleases
import androidx.compose.material.icons.rounded.SportsEsports
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.TrendingUp
import androidx.compose.material.icons.rounded.VideogameAssetOff
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.core.nativecore.FolderKind
import dev.zlauncher.ui.home.folderNameRes

/**
 * The rows of the Home folders page: one switch for each Smart Folder (Favourites, Recent, Most played, New,
 * Never played, Apps, Emulators, Hidden). A folder switched off leaves the Home; its games stay where they are.
 */
class HomeFolderRows(private val model: SettingsModel, private val context: Context) {
    /** The rows of the page, in Home order. */
    fun build(): List<SettingRow> = model.data.homeFolders.mapNotNull { (kind, shown) -> row(kind, shown) }

    /** The switch of the folder of [kind]; `null` for a kind with no name of its own. */
    private fun row(kind: FolderKind, shown: Boolean): SettingRow? {
        val name = folderNameRes(kind) ?: return null
        val control = Control.Switch(shown) { on -> model.change(refreshHome = true) { it.setHomeFolderShown(kind, on) } }
        return SettingRow("home_folder_${kind.name.lowercase()}", iconOf(kind), context.getString(name), null, control)
    }

    /** The icon of a Smart Folder kind. */
    private fun iconOf(kind: FolderKind): ImageVector = when (kind) {
        FolderKind.FAVORITES -> Icons.Rounded.Star
        FolderKind.RECENT -> Icons.Rounded.History
        FolderKind.MOST_PLAYED -> Icons.Rounded.TrendingUp
        FolderKind.NEW -> Icons.Rounded.NewReleases
        FolderKind.NEVER_PLAYED -> Icons.Rounded.VideogameAssetOff
        FolderKind.APPS -> Icons.Rounded.Apps
        FolderKind.EMULATORS -> Icons.Rounded.SportsEsports
        FolderKind.HIDDEN -> Icons.Rounded.VisibilityOff
        FolderKind.PLATFORM, FolderKind.COLLECTION -> Icons.Rounded.Folder
    }
}
