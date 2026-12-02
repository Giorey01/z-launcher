package dev.zlauncher.pods.builtin.perf

import dev.zlauncher.core.nativecore.PerfDelta
import dev.zlauncher.core.nativecore.PerfFrameStat
import dev.zlauncher.core.nativecore.PerfMetric
import dev.zlauncher.core.nativecore.PerfSeries
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt

/** How a change between two recordings reads: better, worse, or nothing to say. */
enum class PerfVerdict {
    /** The second recording is better in this statistic. */
    BETTER,

    /** The second recording is worse. */
    WORSE,

    /** No change, or one of the two has no value. */
    SAME,
}

/** What a chart of a saved recording draws: one value per point (`null` where the point has none) and the points that had stutters. */
class RunChartData(
    /** The value of each point; a `null` leaves a gap. */
    val values: List<Float?>,
    /** Whether each point holds at least one frame that stuttered. */
    val hitches: BooleanArray,
    /** The top of the chart, in the unit of [values]. */
    val ceiling: Float,
)

/**
 * The numbers behind the charts and the comparison of a saved recording (`docs/spec/perf.md` sections 5.1 and 8, RF-92). The core
 * already reduced the series to a few hundred points; this only picks columns, a scale and the direction of a change. Pure.
 */
object PerfRunMath {
    /** The step the top of the frame-rate chart is rounded up to, frames per second. */
    private const val FPS_STEP = 30f

    /** The step the top of the slowest-frame chart is rounded up to, milliseconds. */
    private const val FRAME_STEP_MS = 20f

    /** The smallest change of a percentage that counts as a change. */
    private const val SAME_PERCENT = 0.5

    /** The column of [metric] in the points of [series], `-1` when the series does not carry it. */
    fun columnOf(series: PerfSeries, metric: PerfMetric): Int = series.metrics.indexOf(metric)

    /** The chart of [metric]: its value at each point, the points with stutters, and a top rounded up to a multiple of [step]. */
    fun chart(series: PerfSeries, metric: PerfMetric, step: Float): RunChartData {
        val column = columnOf(series, metric)
        val values = series.points.map { point -> if (column < 0) null else point.values.getOrNull(column)?.toFloat() }
        val hitches = BooleanArray(series.points.size) { series.points[it].hitches > 0u }
        val top = values.filterNotNull().maxOrNull() ?: 0f
        return RunChartData(values, hitches, niceCeiling(top, step))
    }

    /** The frame-rate chart of [series]. */
    fun fpsChart(series: PerfSeries): RunChartData = chart(series, PerfMetric.FPS, FPS_STEP)

    /** The chart of the slowest frame of each point, milliseconds. */
    fun slowestChart(series: PerfSeries): RunChartData = chart(series, PerfMetric.FRAME_TIME_MAX_MS, FRAME_STEP_MS)

    /** [top] rounded up to a multiple of [step], and at least one [step], so an all-zero or empty chart still has a scale. */
    fun niceCeiling(top: Float, step: Float): Float = maxOf(step, ceil(top / step) * step)

    /** Whether a bigger value of [stat] is an improvement: the frame rates are, the frame times and the stutters are not. */
    fun higherIsBetter(stat: PerfFrameStat): Boolean = when (stat) {
        PerfFrameStat.FPS_AVG, PerfFrameStat.FPS_LOW1, PerfFrameStat.FPS_LOW01, PerfFrameStat.FPS_MIN, PerfFrameStat.FPS_MAX -> true
        PerfFrameStat.FRAME_TIME_AVG_MS, PerfFrameStat.FRAME_TIME_MAX_MS, PerfFrameStat.HITCHES -> false
    }

    /** How the change [delta] of [stat] reads. A change under half a percent, or without the two values, is [PerfVerdict.SAME]. */
    fun verdict(stat: PerfFrameStat, delta: PerfDelta): PerfVerdict {
        val diff = delta.diff ?: return PerfVerdict.SAME
        val small = delta.diffPct?.let { abs(it) < SAME_PERCENT } ?: (diff == 0.0)
        return when {
            small -> PerfVerdict.SAME
            (diff > 0) == higherIsBetter(stat) -> PerfVerdict.BETTER
            else -> PerfVerdict.WORSE
        }
    }

    /** The change as a signed percentage ("+3%"), or `null` when it has no percentage (the first value was zero or one is missing). */
    fun percentText(delta: PerfDelta): String? = delta.diffPct?.let { pct ->
        val whole = pct.roundToInt()
        if (whole > 0) "+$whole%" else "$whole%"
    }
}
