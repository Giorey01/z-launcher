package dev.zlauncher.perf.shizuku

import dev.zlauncher.perf.PerfWire
import dev.zlauncher.perf.SystemFiles
import kotlin.system.exitProcess

/**
 * The reading service Shizuku starts in its own process (suffix `perf`, apart from the file service of the saves). It has a
 * public no-argument constructor because the Shizuku server creates it by class name. Everything it does is in [PerfProbe].
 */
class PerfProbeService : IPerfService.Stub() {
    /** The files and the dump routes of this process: binder first, the `dumpsys` command as the fallback. */
    private val probe = PerfProbe(SystemFiles(), SurfaceFlingerDump(listOf(BinderDumpRoute(), ExecDumpRoute())))

    override fun destroy() {
        exitProcess(0)
    }

    override fun layers(): String = probe.layers()

    override fun sample(layer: String, maxZones: Int): Array<String> = PerfWire.encode(probe.sample(layer, maxZones))

    override fun route(): String = probe.route()
}
