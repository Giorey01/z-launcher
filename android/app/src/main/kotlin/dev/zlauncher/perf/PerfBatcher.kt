package dev.zlauncher.perf

import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfSamplerPlan

/**
 * Holds the readings until there are enough to hand to the core in one call (`docs/spec/perf.md` section 7): a block of
 * `blockReadings`, one reading when somebody watches the live view, or whatever has waited `blockMaxMs`.
 */
class PerfBatcher(private val plan: PerfSamplerPlan) {
    /** The readings not yet handed over, in order. */
    private val held = ArrayList<PerfReading>()

    /** The time the oldest held reading came in, ms on the sampler's clock. */
    private var heldSinceMs = 0L

    /** Adds [reading], read at [nowMs]; returns the block to push when one is due, else `null`. [watched]: the live view is on screen. */
    fun add(reading: PerfReading, nowMs: Long, watched: Boolean): List<PerfReading>? {
        if (held.isEmpty()) heldSinceMs = nowMs
        held += reading
        val target = (if (watched) plan.liveBlockReadings else plan.blockReadings).toInt().coerceAtLeast(1)
        val due = held.size >= target || nowMs - heldSinceMs >= plan.blockMaxMs.toLong()
        return if (due) drain() else null
    }

    /** Takes everything held, for the last push. */
    fun drain(): List<PerfReading> = held.toList().also { held.clear() }
}
