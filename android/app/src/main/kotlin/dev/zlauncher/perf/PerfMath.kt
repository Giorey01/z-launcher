package dev.zlauncher.perf

import kotlin.math.abs
import kotlin.math.roundToInt

/** From this size up (in the unit a device reports) a battery current is taken to be in microamperes, below it in mA. */
private const val MICRO_AMP_FLOOR = 10_000

/** Units in one milli-unit. */
private const val MILLI = 1000

/** Bytes in one KiB, the unit of `/proc/meminfo`. */
private const val KIB = 1024L

/** The small conversions between what Android gives and what the core expects (`docs/spec/perf.md` section 2). */
object PerfMath {
    /**
     * The battery current in mA from what `BATTERY_PROPERTY_CURRENT_NOW` returned. Android documents microamperes but some
     * devices answer in milliamperes; no phone draws 10 mA while a game runs, so a value below [MICRO_AMP_FLOOR] is mA already.
     * `Int.MIN_VALUE` (unsupported) and 0 (what unsupported devices often answer) give `null`. The sign is kept as the device gives it.
     */
    fun currentMa(raw: Int): Int? = when {
        raw == Int.MIN_VALUE || raw == 0 -> null
        abs(raw) >= MICRO_AMP_FLOOR -> raw / MILLI
        else -> raw
    }

    /** Android's thermal headroom times 1000, or `null` when it is not a usable number (NaN while unsupported or called too often). */
    fun headroomMilli(headroom: Float): Int? =
        if (headroom.isNaN() || headroom.isInfinite() || headroom < 0f) null else (headroom * MILLI).roundToInt()

    /** The text of a `/proc/meminfo` made from the numbers of `ActivityManager.MemoryInfo`, bytes; `null` without a total. */
    fun meminfoText(totalBytes: Long, availableBytes: Long): String? =
        if (totalBytes <= 0L) null else "MemTotal: ${totalBytes / KIB} kB\nMemAvailable: ${availableBytes.coerceAtLeast(0L) / KIB} kB\n"
}
