package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Widgets
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.HomeWidget
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import kotlinx.coroutines.launch

/** The string of the name of [widget]. */
internal fun widgetLabel(widget: HomeWidget): Int = when (widget) {
    HomeWidget.CLOCK -> R.string.widget_clock
    HomeWidget.LAST_PLAYED -> R.string.widget_last_played
    HomeWidget.RECENT -> R.string.widget_recent
    HomeWidget.RANDOM_GAME -> R.string.widget_random
    HomeWidget.TODAY -> R.string.widget_today
    HomeWidget.IMAGE -> R.string.widget_image
}

/** [on] with [widget] turned on or off, in the order the page lists them. */
internal fun toggled(on: List<HomeWidget>, widget: HomeWidget, enabled: Boolean): List<HomeWidget> =
    HomeWidget.entries.filter { if (it == widget) enabled else it in on }

/**
 * The Home widgets page (RF-64): a switch per widget; the ones on open the Home grid in this order. The list is kept by
 * the core and read again when the page opens.
 */
class WidgetRows(private val app: AppViewModel, private val context: Context) {
    /** The rows of the page. */
    fun build(on: List<HomeWidget>): List<SettingRow> = HomeWidget.entries.map { widget ->
        SettingRow(
            "widget:" + widget.name, Icons.Rounded.Widgets, context.getString(widgetLabel(widget)), null,
            Control.Switch(widget in on) { enabled -> store(toggled(on, widget, enabled)) },
        )
    }

    /** Stores the widgets on, then lets every screen read again. */
    private fun store(list: List<HomeWidget>) {
        app.viewModelScope.launch {
            try {
                app.zl.core.call { it.setHomeWidgets(list) }
                app.homeWidgets = list
                app.refresh()
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }
}
