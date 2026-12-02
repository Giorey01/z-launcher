package dev.zlauncher.perf.shizuku

import dev.zlauncher.perf.RawSample
import dev.zlauncher.perf.SystemFiles

/**
 * What the privileged service does at each reading: the files with the rights of the shell and the two dumps of
 * SurfaceFlinger. Kept apart from the Binder class so it can be tested with fake files and fake routes.
 */
class PerfProbe(private val files: SystemFiles, private val dump: SurfaceFlingerDump) {
    /** The output of `--list`, empty when no route could get it. */
    fun layers(): String = dump.run(listOf("--list")).orEmpty()

    /** One reading; the latency of [layer] is left out when [layer] is empty or the dump failed. */
    fun sample(layer: String, maxZones: Int): RawSample {
        val base = files.sample(maxZones, privileged = true)
        val latency = if (layer.isEmpty()) null else dump.run(listOf("--latency", layer))
        return base.copy(latency = latency)
    }

    /** The route of the last dump. */
    fun route(): String = dump.route
}
