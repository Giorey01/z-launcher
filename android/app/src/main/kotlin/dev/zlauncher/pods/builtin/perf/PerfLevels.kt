package dev.zlauncher.pods.builtin.perf

import androidx.annotation.StringRes
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.PerfLive
import dev.zlauncher.core.nativecore.PerfMetric
import dev.zlauncher.core.nativecore.PerfRecentFrames

/** Why a line has no value (`docs/spec/perf.md` section 6.1): a missing value is never written as a zero. */
enum class PerfGap {
    /** The value comes from the compositor or from files only the shell can read, and Shizuku is not serving them. */
    NEEDS_SHIZUKU,

    /** The device did not give the value (a file that cannot be read, a sensor that is missing). */
    NOT_READABLE,
}

/**
 * A line of the overlay's panel: the metric it reads ([metric], `null` for the two computed lines), whether it can only be read
 * through Shizuku ([needsShizuku], `docs/spec/perf.md` section 2), its [label] and the [format] of its value with the unit.
 */
enum class PerfLine(val metric: PerfMetric?, val needsShizuku: Boolean, @StringRes val label: Int, @StringRes val format: Int) {
    /** Frames per second. */
    FPS(PerfMetric.FPS, true, R.string.pod_perf_row_fps, R.string.pod_perf_fmt_fps),

    /** The 1% low frame rate of the recent frames. */
    LOW_1(null, true, R.string.pod_perf_row_low1, R.string.pod_perf_fmt_fps),

    /** Frames that stuttered since the run started. */
    HITCHES(null, true, R.string.pod_perf_row_hitches, R.string.pod_perf_fmt_count),

    /** CPU load, percent. */
    CPU_LOAD(PerfMetric.CPU_LOAD_PCT, true, R.string.pod_perf_row_cpu, R.string.pod_perf_fmt_pct),

    /** Mean CPU frequency, MHz. */
    CPU_FREQ(PerfMetric.CPU_FREQ_MHZ, false, R.string.pod_perf_row_cpu_freq, R.string.pod_perf_fmt_mhz),

    /** GPU load, percent. */
    GPU_LOAD(PerfMetric.GPU_LOAD_PCT, true, R.string.pod_perf_row_gpu, R.string.pod_perf_fmt_pct),

    /** GPU frequency, MHz. */
    GPU_FREQ(PerfMetric.GPU_FREQ_MHZ, true, R.string.pod_perf_row_gpu_freq, R.string.pod_perf_fmt_mhz),

    /** CPU temperature, degrees Celsius. */
    TEMP_CPU(PerfMetric.TEMP_CPU, false, R.string.pod_perf_row_temp_cpu, R.string.pod_perf_fmt_c),

    /** GPU temperature, degrees Celsius. */
    TEMP_GPU(PerfMetric.TEMP_GPU, false, R.string.pod_perf_row_temp_gpu, R.string.pod_perf_fmt_c),

    /** Body temperature, degrees Celsius. */
    TEMP_SKIN(PerfMetric.TEMP_SKIN, false, R.string.pod_perf_row_temp_skin, R.string.pod_perf_fmt_c),

    /** Power drawn from the battery, mW. */
    POWER(PerfMetric.POWER_MW, false, R.string.pod_perf_row_power, R.string.pod_perf_fmt_mw),

    /** Battery current, mA. */
    CURRENT(PerfMetric.BATTERY_MA, false, R.string.pod_perf_row_current, R.string.pod_perf_fmt_ma),

    /** Battery temperature, degrees Celsius. */
    TEMP_BATTERY(PerfMetric.TEMP_BATTERY, false, R.string.pod_perf_row_temp_battery, R.string.pod_perf_fmt_c),

    /** RAM in use, MB. */
    RAM(PerfMetric.RAM_USED_MB, false, R.string.pod_perf_row_ram, R.string.pod_perf_fmt_mb),

    /** Android's thermal headroom, 1.0 being the limit. */
    HEADROOM(PerfMetric.THERMAL_HEADROOM, false, R.string.pod_perf_row_headroom, R.string.pod_perf_fmt_ratio),
}

/** A line with its value, or with the reason it has none. */
data class PerfLineValue(
    /** Which line. */
    val line: PerfLine,
    /** The value in the unit of the line, `null` when there is none. */
    val value: Double?,
    /** Why there is no value; `null` when there is one. */
    val gap: PerfGap?,
)

/** What a level shows of a reading. */
data class PerfPanelModel(
    /** The lines to draw. A line that needs Shizuku and has no value is left out ([needsShizukuHint] explains), except the frame rate. */
    val lines: List<PerfLineValue>,
    /** Whether the panel should say that some values need Shizuku. */
    val needsShizukuHint: Boolean,
    /** Whether to draw the graph of the frame times: the level asks for it and Shizuku is serving the frames. */
    val graph: Boolean,
)

/**
 * The four levels of detail of the performance overlay, as in SteamOS (`docs/spec/perf.md` section 6.1). Each level contains the
 * previous one. Which level is chosen is stored by the core; this decides only what each shows. Pure.
 */
object PerfLevels {
    /** Level 1: the frame rate alone. */
    const val FPS_ONLY = 1

    /** Level 2: the frame rate and the graph of the frame times. */
    const val WITH_GRAPH = 2

    /** Level 3: loads, frequencies and temperatures of the CPU and the GPU. */
    const val LOADS = 3

    /** Level 4: everything. */
    const val ALL = 4

    /** Microseconds in a second: the frame time of the core is in microseconds. */
    private const val MICROS_PER_SECOND = 1_000_000.0

    /** The lines of level 3 (after the frame rate). */
    private val LOAD_LINES = listOf(
        PerfLine.CPU_LOAD, PerfLine.CPU_FREQ, PerfLine.GPU_LOAD, PerfLine.GPU_FREQ, PerfLine.TEMP_CPU, PerfLine.TEMP_GPU,
    )

    /** The lines level 4 adds: the stutter figures, the battery, the memory and the thermal margin. */
    private val EXTRA_LINES = listOf(
        PerfLine.LOW_1, PerfLine.HITCHES, PerfLine.TEMP_SKIN, PerfLine.POWER, PerfLine.CURRENT, PerfLine.TEMP_BATTERY, PerfLine.RAM,
        PerfLine.HEADROOM,
    )

    /** The level after [level] among [choices]; after the last one, the first. [level] itself when there is no choice. */
    fun next(level: Int, choices: List<Int>): Int {
        val sorted = choices.sorted()
        return sorted.firstOrNull { it > level } ?: sorted.firstOrNull() ?: level
    }

    /** The name of [level] (what it shows), as a string resource. */
    @StringRes
    fun nameOf(level: Int): Int = when {
        level <= FPS_ONLY -> R.string.pod_perf_level_1
        level == WITH_GRAPH -> R.string.pod_perf_level_2
        level == LOADS -> R.string.pod_perf_level_3
        else -> R.string.pod_perf_level_4
    }

    /** Whether [level] draws the graph of the frame times. */
    fun showsGraph(level: Int): Boolean = level >= WITH_GRAPH

    /** The lines [level] shows, in order; a level outside 1 to 4 counts as the nearest. */
    fun linesOf(level: Int): List<PerfLine> = when {
        level <= WITH_GRAPH -> listOf(PerfLine.FPS)
        level == LOADS -> listOf(PerfLine.FPS) + LOAD_LINES
        else -> listOf(PerfLine.FPS) + LOAD_LINES + EXTRA_LINES
    }

    /** The value of [line] in [live] and [recent], `null` when there is none. */
    fun valueOf(line: PerfLine, live: PerfLive?, recent: PerfRecentFrames?): Double? = when (line) {
        PerfLine.LOW_1 -> recent?.low1Us?.takeIf { it > 0u }?.let { MICROS_PER_SECOND / it.toDouble() }
        PerfLine.HITCHES -> live?.takeIf { it.hitches != null }?.hitchesTotal?.toDouble()
        else -> line.metric?.let { PerfLiveText.valueOf(live, it) }
    }

    /** The lines of [level] with their values; [privileged] says whether Shizuku is serving the readings. */
    fun panel(level: Int, live: PerfLive?, recent: PerfRecentFrames?, privileged: Boolean): PerfPanelModel {
        val all = linesOf(level).map { line ->
            val value = valueOf(line, live, recent)
            val gap = when {
                value != null -> null
                line.needsShizuku && !privileged -> PerfGap.NEEDS_SHIZUKU
                else -> PerfGap.NOT_READABLE
            }
            PerfLineValue(line, value, gap)
        }
        val lines = all.filter { it.line == PerfLine.FPS || it.gap != PerfGap.NEEDS_SHIZUKU }
        return PerfPanelModel(lines, all.any { it.gap == PerfGap.NEEDS_SHIZUKU }, privileged && showsGraph(level))
    }
}
