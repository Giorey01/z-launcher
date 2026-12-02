package dev.zlauncher.pods.builtin.perf

import dev.zlauncher.core.nativecore.PerfLive
import dev.zlauncher.core.nativecore.PerfMetric
import kotlin.math.roundToInt

/** What the overlay writes where a value is missing: a missing value is not a zero (`docs/spec/perf.md` section 2). */
const val NO_VALUE = "--"

/** The numbers of a [PerfLive] the overlay shows, and how it writes them. Pure: the strings come from the app. */
object PerfLiveText {
    /** The temperatures that count for the one number of the compact view. */
    private val TEMPERATURES = listOf(PerfMetric.TEMP_CPU, PerfMetric.TEMP_GPU, PerfMetric.TEMP_SKIN, PerfMetric.TEMP_BATTERY)

    /** The value of [metric] in [live], `null` when the reading does not have it. */
    fun valueOf(live: PerfLive?, metric: PerfMetric): Double? = live?.values?.firstOrNull { it.metric == metric }?.value

    /** The frame rate. */
    fun fps(live: PerfLive?): Double? = valueOf(live, PerfMetric.FPS)

    /** The hottest temperature the reading has, degrees Celsius. */
    fun hottestC(live: PerfLive?): Double? = TEMPERATURES.mapNotNull { valueOf(live, it) }.maxOrNull()

    /** [value] as a whole number, or [NO_VALUE]. */
    fun whole(value: Double?): String = value?.roundToInt()?.toString() ?: NO_VALUE
}
