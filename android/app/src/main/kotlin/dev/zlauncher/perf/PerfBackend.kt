package dev.zlauncher.perf

import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.PerfPush
import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfRunInfo
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import dev.zlauncher.core.nativecore.PerfStart
import dev.zlauncher.core.nativecore.perfPickLayer
import dev.zlauncher.core.nativecore.perfSamplerPlan

/** What the sampling needs from the core, so the controller can be tried against a fake. */
interface PerfBackend {
    /** The pacing of the sampling (`zl-config`). */
    fun plan(): PerfSamplerPlan

    /** The interval the user chose, ms. */
    suspend fun intervalMs(): Long

    /** Whether [gameId] is recorded every time it runs. */
    suspend fun always(gameId: Long): Boolean

    /** Starts a recording or a live view; returns its handle. */
    suspend fun start(start: PerfStart): ULong

    /** Hands a block of readings to run [handle]. */
    suspend fun push(handle: ULong, block: List<PerfReading>): PerfPush

    /** Ends run [handle] at [endedAt] (Unix seconds); the saved run, or `null` for a live view or an empty recording. */
    suspend fun stop(handle: ULong, endedAt: Long): PerfRunInfo?

    /** The layer of [packageName] in the text of `--list`, `null` when it has none yet. */
    fun pickLayer(list: String, packageName: String): String?
}

/** The layer of [packageName] in the text of `--list`, `null` when the core finds none (the code `perf_layer_not_found`). */
@Suppress("SwallowedException")
fun pickLayerOrNull(list: String, packageName: String): String? = try {
    perfPickLayer(list, packageName)
} catch (e: CoreException) {
    null
}

/** [PerfBackend] on the Rust core. */
class CorePerfBackend(private val core: CoreProvider) : PerfBackend {
    override fun plan(): PerfSamplerPlan = perfSamplerPlan()

    override suspend fun intervalMs(): Long = core.call { it.perfIntervalMs() }.toLong()

    override suspend fun always(gameId: Long): Boolean = core.call { it.perfGameAlways(gameId) }

    override suspend fun start(start: PerfStart): ULong = core.call { it.perfStart(start) }

    override suspend fun push(handle: ULong, block: List<PerfReading>): PerfPush = core.call { it.perfPush(handle, block) }

    override suspend fun stop(handle: ULong, endedAt: Long): PerfRunInfo? = core.call { it.perfStop(handle, endedAt) }

    override fun pickLayer(list: String, packageName: String): String? = pickLayerOrNull(list, packageName)
}
