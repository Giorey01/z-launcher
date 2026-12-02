package dev.zlauncher.perf

import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import kotlinx.coroutines.delay

/** Where the blocks of readings go (the core). */
interface BlockSink {
    /** Hands over a block; `false` when sampling should stop (the run is full, or the core refused). */
    suspend fun push(block: List<PerfReading>): Boolean
}

/**
 * The sampling loop (`docs/spec/perf.md` sections 7 and 10): one reading per interval from the [source], held by the
 * [PerfBatcher] and handed to the [sink] in blocks, never one call to the core per reading unless the live view is watched.
 * The list of layers is asked at the start and when the layer is lost ([LayerTracker]). Pure: the clock, the source and
 * the sink come from outside.
 */
class PerfSampler(
    private val source: ReadingSource,
    private val sink: BlockSink,
    plan: PerfSamplerPlan,
    private val pickLayer: (list: String) -> String?,
    private val watched: () -> Boolean,
    private val clock: () -> Long,
) {
    /** The layer in use. */
    private val layers = LayerTracker(plan)

    /** The readings waiting for their block. */
    private val batcher = PerfBatcher(plan)

    /** The clock at the start, the zero of the readings' times. */
    private val startMs = clock()

    /** One reading and, when a block is due, its push; `false` when sampling should stop. */
    suspend fun step(): Boolean {
        val now = clock()
        if (source.privileged && layers.shouldAskList()) {
            layers.found(runCatching { source.layers()?.let(pickLayer) }.getOrNull())
        }
        val tMs = (now - startMs).coerceAtLeast(0L)
        val reading = runCatching { source.read(tMs, layers.current) }.getOrElse { emptyReading(tMs) }
        if (source.privileged) layers.sawLatency(reading.latency)
        val block = batcher.add(reading, now, watched()) ?: return true
        return sink.push(block)
    }

    /** Hands over what is still held. Call it once, when sampling ends. */
    suspend fun flush() {
        val rest = batcher.drain()
        if (rest.isNotEmpty()) sink.push(rest)
    }

    /** Reads every [intervalMs] until [step] says to stop or the coroutine is cancelled; the time of the work is taken off the wait. */
    suspend fun run(intervalMs: Long) {
        var going = true
        while (going) {
            val began = clock()
            going = step()
            if (going) delay((intervalMs - (clock() - began)).coerceAtLeast(1L))
        }
    }
}
