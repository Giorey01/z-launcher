package dev.zlauncher.perf

import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import dev.zlauncher.core.nativecore.PerfZone

/**
 * The raw texts of one reading of the files and commands, as the privileged service hands them back in one call. A text
 * that could not be read is `null`. The core does the parsing (`docs/spec/perf.md` section 2).
 */
data class RawSample(
    /** Output of `dumpsys SurfaceFlinger --latency <layer>`. */
    val latency: String? = null,
    /** Content of `/proc/stat`. */
    val procStat: String? = null,
    /** Content of `/proc/meminfo`. */
    val meminfo: String? = null,
    /** Content of the kgsl busy file. */
    val gpuBusy: String? = null,
    /** Content of the GPU frequency file. */
    val gpuFreq: String? = null,
    /** Content of each core's `scaling_cur_freq`, by core; `null` for one that is off or not readable. */
    val cpuFreqsKhz: List<String?> = emptyList(),
    /** The thermal zones that could be read, as (type, temp) texts. */
    val zones: List<Pair<String, String>> = emptyList(),
)

/** What Android's battery APIs gave; each part may be missing. */
data class BatteryParts(
    /** Current in mA, negative while discharging. */
    val ma: Int?,
    /** Voltage in mV. */
    val mv: Int?,
    /** Temperature in tenths of a degree. */
    val tempDeci: Int?,
) {
    /** The common values. */
    companion object {
        /** Nothing was readable. */
        val NONE = BatteryParts(null, null, null)
    }
}

/** What an app can read without any special right: the battery, the thermal headroom and the files that are not denied. */
interface DeviceReadings {
    /** The battery's current, voltage and temperature. */
    fun battery(): BatteryParts

    /** Android's thermal headroom times 1000, `null` where unsupported. */
    fun headroomMilli(): Int?

    /** The files of `/proc` and `/sys` the app may read itself (meminfo, core frequencies, thermal zones). */
    fun files(maxZones: Int): RawSample

    /** A `/proc/meminfo` text made from `ActivityManager`, for when the file is denied. */
    fun meminfoFallback(): String?
}

/** What Shizuku adds: the frames, the loads and the GPU, read by a process with the rights of the shell. */
interface PrivilegedReadings {
    /** The output of `dumpsys SurfaceFlinger --list`, `null` if it could not be had. */
    fun layers(): String?

    /** One reading of everything in a single call; [layer] empty or `null` leaves the latency out. `null` when the service is gone. */
    fun sample(layer: String?, maxZones: Int): RawSample?
}

/** Where the sampler gets its readings. */
interface ReadingSource {
    /** Whether the frame and GPU data come with the readings (Shizuku is serving them). */
    val privileged: Boolean

    /** The list of layers of SurfaceFlinger, or `null` (no privileged reader). */
    fun layers(): String?

    /** One reading at [tMs] since the start, with the frames of [layer] when there is one. Never throws: what fails is absent. */
    fun read(tMs: Long, layer: String?): PerfReading

    /** Lets go of what the source holds. */
    fun close() = Unit
}

/** A reading with nothing in it, for an instant when everything failed. */
fun emptyReading(tMs: Long): PerfReading = PerfReading(
    tMs = tMs.coerceAtLeast(0L).toUInt(), layer = null, latency = null, procStat = null, meminfo = null,
    cpuFreqsKhz = emptyList(), gpuBusy = null, gpuFreq = null, thermal = emptyList(),
    batteryMa = null, batteryMv = null, batteryTempDc = null, thermalHeadroomMilli = null,
)

/**
 * The readings of the device, completed by the privileged reader when there is one. What the privileged reader gives wins;
 * what it lacks comes from the app's own reads; each part fails alone (`docs/spec/perf.md` section 2).
 */
class SystemReadingSource(
    private val device: DeviceReadings,
    private val privilegedReadings: PrivilegedReadings?,
    private val plan: PerfSamplerPlan,
    private val onClose: () -> Unit = {},
) : ReadingSource {
    override val privileged: Boolean get() = privilegedReadings != null

    override fun close() = onClose()

    override fun layers(): String? = privilegedReadings?.let { runCatching { it.layers() }.getOrNull() }

    override fun read(tMs: Long, layer: String?): PerfReading {
        val zones = plan.maxThermalZones.toInt()
        val remote = privilegedReadings?.let { runCatching { it.sample(layer, zones) }.getOrNull() }
        val files = remote ?: runCatching { device.files(zones) }.getOrNull()
        val battery = runCatching { device.battery() }.getOrDefault(BatteryParts.NONE)
        return emptyReading(tMs).copy(
            layer = layer.takeIf { remote?.latency != null },
            latency = remote?.latency,
            procStat = files?.procStat,
            meminfo = files?.meminfo ?: runCatching { device.meminfoFallback() }.getOrNull(),
            cpuFreqsKhz = files?.cpuFreqsKhz.orEmpty(),
            gpuBusy = files?.gpuBusy,
            gpuFreq = files?.gpuFreq,
            thermal = files?.zones.orEmpty().map { PerfZone(kind = it.first, temp = it.second) },
            batteryMa = battery.ma,
            batteryMv = battery.mv,
            batteryTempDc = battery.tempDeci,
            thermalHeadroomMilli = runCatching { device.headroomMilli() }.getOrNull(),
        )
    }
}
