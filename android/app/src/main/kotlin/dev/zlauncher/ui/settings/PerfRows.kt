package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.Tune
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.perfIntervalChoices
import dev.zlauncher.core.nativecore.perfLevelChoices
import dev.zlauncher.pods.builtin.perf.PerfLevels

/** Milliseconds in a second, to write an interval in seconds. */
private const val MS_PER_SECOND = 1000f

/**
 * The rows of the Performance page (`docs/spec/perf.md` sections 6 and 6.1): how often a game is measured and
 * which detail level the overlay shows. Both are kept by the core; the overlay offers the level too.
 */
class PerfRows(private val model: SettingsModel, private val context: Context) {
    /** The text of the string [id] with [args]. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The rows of the page. */
    fun build(): List<SettingRow> = listOf(helpRow(), intervalRow(), levelRow())

    /** What the two choices are for. */
    private fun helpRow() = SettingRow("perf_help", Icons.Rounded.Info, s(R.string.pod_perf_settings_title), s(R.string.pod_perf_settings_help))

    /** The interval between two measures. */
    private fun intervalRow(): SettingRow {
        val choices = perfIntervalChoices().map { it.toInt() }
        val labels = choices.map { s(R.string.pod_perf_fmt_interval, it / MS_PER_SECOND) }
        val picked = choices.indexOf(model.data.perfIntervalMs).coerceAtLeast(0)
        val control = Control.Dropdown(labels, picked) { i -> model.change { it.setPerfIntervalMs(choices[i].toUInt()) } }
        return SettingRow("perf_interval", Icons.Rounded.Timer, s(R.string.pod_perf_settings_interval), null, control)
    }

    /** The detail level of the overlay. */
    private fun levelRow(): SettingRow {
        val choices = perfLevelChoices().map { it.toInt() }
        val labels = choices.map { s(PerfLevels.nameOf(it)) }
        val picked = choices.indexOf(model.data.perfLevel).coerceAtLeast(0)
        val control = Control.Dropdown(labels, picked) { i -> model.change { it.setPerfLevel(choices[i].toUInt()) } }
        return SettingRow("perf_level", Icons.Rounded.Tune, s(R.string.pod_perf_level_label), null, control)
    }
}
