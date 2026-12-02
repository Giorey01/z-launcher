package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Apps
import androidx.compose.material.icons.rounded.Gamepad
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.SwapVert
import androidx.compose.material.icons.rounded.ViewAgenda
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.overlay.OverlayPermission
import dev.zlauncher.overlay.OverlaySetting

/**
 * The rows of the Overlay page (`docs/spec/overlay.md`): the switch for overlays as a whole, one switch and one position
 * for each overlay the installed Pods offer, the permission the bubble needs and where to find the Quick Settings tile.
 * All of them use the controls the pad already drives, so the page is pad-navigable like the others.
 */
class OverlayRows(private val app: AppViewModel, private val context: Context) {
    /** The text of the string [id] with [args]. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The rows of the page. */
    fun build(): List<SettingRow> {
        val prefs = app.overlays.prefs
        return listOf(enabledRow(prefs.enabled)) + perOverlayRows(prefs.entries) + listOf(permissionRow(), tileRow(), shortcutRow())
    }

    /** The switch of overlays as a whole. */
    private fun enabledRow(enabled: Boolean) = SettingRow(
        "overlay_enabled", Icons.Rounded.Layers, s(R.string.st_overlay_enabled), s(R.string.st_overlay_enabled_sub),
        Control.Switch(enabled) { app.overlays.prefs.turnAll(it) },
    )

    /** A switch and, when there is more than one overlay, a position for each; a note when there is none. */
    private fun perOverlayRows(entries: List<OverlaySetting>): List<SettingRow> {
        if (entries.isEmpty()) {
            return listOf(SettingRow("overlay_none", Icons.Rounded.Apps, s(R.string.st_overlay_none), s(R.string.st_overlay_none_sub)))
        }
        return entries.flatMapIndexed { index, entry ->
            listOfNotNull(switchRow(entry), positionRow(entry, index, entries.size))
        }
    }

    /** The switch of one overlay. */
    private fun switchRow(entry: OverlaySetting) = SettingRow(
        "overlay_on:${entry.key}", Icons.Rounded.ViewAgenda, entry.label, null,
        Control.Switch(entry.on) { app.overlays.prefs.setOn(entry.key, it) },
    )

    /** The position of one overlay, moved with Left and Right; none with a single overlay. */
    private fun positionRow(entry: OverlaySetting, index: Int, count: Int): SettingRow? {
        if (count < 2) return null
        val slider = Control.Slider(
            value = (index + 1).toFloat(), min = 1f, max = count.toFloat(), step = 1f,
            label = s(R.string.st_overlay_position_value, index + 1, count),
        ) { app.overlays.prefs.moveTo(entry.key, it.toInt() - 1) }
        return SettingRow(
            "overlay_pos:${entry.key}", Icons.Rounded.SwapVert, s(R.string.st_overlay_position, entry.label),
            s(R.string.st_overlay_position_sub), slider,
        )
    }

    /** "Display over other apps": says whether it is given and why it is asked; A opens the page where it is given. */
    private fun permissionRow(): SettingRow {
        val granted = OverlayPermission.granted(context)
        return SettingRow(
            "overlay_permission", Icons.Rounded.Lock, s(R.string.st_overlay_permission),
            s(if (granted) R.string.st_overlay_permission_on else R.string.st_overlay_permission_off),
            Control.Chevron,
            onActivate = { runCatching { context.startActivity(OverlayPermission.settingsIntent(context)) } },
        )
    }

    /** The pad shortcut (RF-88): whether its accessibility service is on; A opens the system page that turns it on. */
    private fun shortcutRow(): SettingRow {
        val on = OverlayPermission.keyServiceOn(context)
        return SettingRow(
            "overlay_shortcut", Icons.Rounded.Gamepad, s(R.string.st_overlay_shortcut),
            s(if (on) R.string.st_overlay_shortcut_on else R.string.st_overlay_shortcut_off),
            Control.Chevron,
            onActivate = { runCatching { context.startActivity(OverlayPermission.accessibilityIntent()) } },
        )
    }

    /** Where to find the Quick Settings tile. */
    private fun tileRow() = SettingRow("overlay_tile", Icons.Rounded.Apps, s(R.string.st_overlay_tile), s(R.string.st_overlay_tile_sub))
}
