package dev.zlauncher.perf

import java.io.File

/** Name of a CPU folder under `/sys/devices/system/cpu`: `cpu` and its number. */
private val CPU_DIR = Regex("cpu(\\d+)")

/** Name of a thermal zone folder under `/sys/class/thermal`: `thermal_zone` and its number. */
private val ZONE_DIR = Regex("thermal_zone(\\d+)")

/**
 * Reads the files `docs/spec/perf.md` section 2 names, as raw text. [root] is `/` on the device and a folder made like it in
 * the tests. A file that is missing, denied or empty gives `null`, never an exception. Used by the app for what it may read
 * itself and by the privileged service for the rest (in its own process, so it holds no state shared with the app's).
 */
class SystemFiles(private val root: File = File("/")) {
    /** The folders of the CPUs in numeric order, found on the first use (a core that is off still has its folder). */
    private val cpus: List<File> by lazy { numbered(File(root, "sys/devices/system/cpu"), CPU_DIR) }

    /** The folders of the thermal zones in numeric order, found on the first use. */
    private val zoneDirs: List<File> by lazy { numbered(File(root, "sys/class/thermal"), ZONE_DIR) }

    /** The `type` of each zone folder, which never changes: read once. */
    private val zoneTypes = HashMap<String, String>()

    /** The content of the file at [relative] under the root, `null` when it cannot be read or is blank. */
    fun text(relative: String): String? = read(File(root, relative))

    /** The content of [file], `null` when it cannot be read or is blank. */
    private fun read(file: File): String? = runCatching { file.readText() }.getOrNull()?.takeIf { it.isNotBlank() }

    /** The sub-folders of [dir] whose name matches [pattern], in the order of their number. */
    private fun numbered(dir: File, pattern: Regex): List<File> = dir.listFiles().orEmpty()
        .mapNotNull { f -> pattern.matchEntire(f.name)?.let { f to it.groupValues[1].toInt() } }
        .sortedBy { it.second }
        .map { it.first }

    /** The current frequency text of each core, in order; `null` for one that has no readable file. */
    fun cpuFreqs(): List<String?> = cpus.map { read(File(it, "cpufreq/scaling_cur_freq")) }

    /** The GPU load of an Adreno: the percentage file, or the `gpubusy` counters when the first is not there. */
    fun gpuBusy(): String? = text("sys/class/kgsl/kgsl-3d0/gpu_busy_percentage") ?: text("sys/class/kgsl/kgsl-3d0/gpubusy")

    /** The GPU frequency: the devfreq current value (Hz), or the older `gpuclk` (Hz or MHz by kernel). */
    fun gpuFreq(): String? = text("sys/class/kgsl/kgsl-3d0/devfreq/cur_freq") ?: text("sys/class/kgsl/kgsl-3d0/gpuclk")

    /** The (type, temp) texts of the first [max] thermal zones whose both files can be read. */
    fun zones(max: Int): List<Pair<String, String>> = zoneDirs.take(max).mapNotNull { dir ->
        val type = zoneTypes[dir.name] ?: read(File(dir, "type"))?.also { zoneTypes[dir.name] = it }
        val temp = read(File(dir, "temp"))
        if (type != null && temp != null) type to temp else null
    }

    /**
     * Everything the files give in one pass. [privileged] also reads `/proc/stat` and the GPU files, which an app is denied;
     * without it those reads are not even tried.
     */
    fun sample(maxZones: Int, privileged: Boolean): RawSample = RawSample(
        procStat = if (privileged) text("proc/stat") else null,
        meminfo = text("proc/meminfo"),
        gpuBusy = if (privileged) gpuBusy() else null,
        gpuFreq = if (privileged) gpuFreq() else null,
        cpuFreqsKhz = cpuFreqs(),
        zones = zones(maxZones),
    )
}
