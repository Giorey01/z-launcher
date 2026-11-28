package dev.zlauncher.overlay

import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import androidx.lifecycle.ViewModelProvider
import dev.zlauncher.ZLauncherApp
import dev.zlauncher.nav.AppViewModel

/**
 * The "Z-Launcher overlay" tile of Android's Quick Settings (`docs/spec/overlay.md` §3): while a game is in front and
 * overlays are on, it opens the sheet over the game or gives the dashboard the focus. It is the system that binds
 * this service, only while the panel is open; nothing runs during the game.
 */
class OverlayTileService : TileService() {
    /** The launcher's state, shared with its windows. */
    private val app: AppViewModel by lazy {
        val application = application as ZLauncherApp
        ViewModelProvider(application, ViewModelProvider.AndroidViewModelFactory(application))[AppViewModel::class.java]
    }

    /** The panel is open: the tile is active while there are overlays to show. */
    override fun onStartListening() {
        val tile = qsTile ?: return
        tile.state = if (app.overlays.hasSurface) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.updateTile()
    }

    /** Tapped: shows the overlays of the game in progress. */
    override fun onClick() {
        app.overlays.reveal()
    }
}
