package dev.zlauncher.perf

import dev.zlauncher.core.nativecore.PerfSamplerPlan

/** Whether the text of `dumpsys SurfaceFlinger --latency` says the layer is not there (nothing, or only the refresh period). */
fun latencyGone(text: String?): Boolean = text == null || text.lineSequence().count { it.isNotBlank() } < 2

/**
 * Which SurfaceFlinger layer the frames are read from. The list of layers is the heaviest call of the sampler, so it is
 * asked once at the start, again only when the layer stops giving frames (the game recreated its surface), and with a
 * growing wait while no layer of the game exists yet (`docs/spec/perf.md` section 2.1, 10).
 */
class LayerTracker(private val plan: PerfSamplerPlan) {
    /** The layer in use, `null` while none is known. */
    var current: String? = null
        private set

    /** Readings in a row whose latency text said the layer is gone. */
    private var goneRun = 0

    /** Readings still to let pass before the list is asked again. */
    private var waitLeft = 0

    /** The wait after the next failed ask, in readings. */
    private var nextWait = plan.layerRetryMin.toInt()

    /** Whether the list of layers should be asked on this reading; counts down the wait. */
    fun shouldAskList(): Boolean {
        if (current != null) return false
        if (waitLeft > 0) {
            waitLeft--
            return false
        }
        return true
    }

    /** The result of asking: the [layer] chosen, or `null` when the game has none yet. */
    fun found(layer: String?) {
        if (layer != null) {
            current = layer
            goneRun = 0
            nextWait = plan.layerRetryMin.toInt()
        } else {
            waitLeft = nextWait
            nextWait = (nextWait * 2).coerceAtMost(plan.layerRetryMax.toInt())
        }
    }

    /** The latency [text] read from the current layer: enough readings without frames and the layer is dropped. */
    fun sawLatency(text: String?) {
        if (current == null) return
        goneRun = if (latencyGone(text)) goneRun + 1 else 0
        if (goneRun >= plan.layerGoneAfter.toInt()) {
            current = null
            goneRun = 0
            waitLeft = 0
            nextWait = plan.layerRetryMin.toInt()
        }
    }
}
