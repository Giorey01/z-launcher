package dev.zlauncher.pods.builtin.perf

/**
 * What the frame-time graph draws, ready for a canvas: heights as shares of the graph (0 is the bottom, 1 the top, never beyond),
 * the frames that stuttered and the height of the reference line. Arrays, not lists, so drawing allocates nothing.
 */
class FrameGraphModel(
    /** The top of the graph, milliseconds. */
    val ceilingMs: Float,
    /** The height of each column, 0 to 1. A frame slower than [ceilingMs] is clamped to 1. */
    val heights: FloatArray,
    /** Whether each column holds a frame that stuttered. */
    val hitches: BooleanArray,
    /** The height of the reference line (the refresh period of the display), 0 to 1. */
    val referenceHeight: Float,
    /** The reference period, milliseconds. */
    val referenceMs: Float,
)

/**
 * The vertical scale of the frame-time graph (`docs/spec/perf.md` section 4.1). The top is a whole multiple of the refresh period
 * of the display (so the lines stay at the same places while the game runs), the smallest that holds the slowest recent frame
 * with some room, and never more than [MAX_MULTIPLE] periods: a longer frame is clamped to the top and drawn as a spike.
 * Pure: the graph only draws what this gives.
 */
object FrameTimeScale {
    /** The period used before a reading gives the refresh rate: 60 Hz, in milliseconds. */
    const val FALLBACK_PERIOD_MS = 16.667f

    /** The multiples of the refresh period the top of the graph can be, smallest first. */
    private val MULTIPLES = floatArrayOf(2f, 3f, 4f, 6f, 8f)

    /** The longest the top can be, in periods. */
    const val MAX_MULTIPLE = 8f

    /** Room kept above the slowest frame, as a factor, so a frame does not touch the top. */
    private const val HEADROOM = 1.15f

    /** Microseconds in a millisecond. */
    private const val MICROS_PER_MS = 1000f

    /** The refresh period in milliseconds from the core's microseconds, or the 60 Hz fallback. */
    fun periodMs(refreshUs: UInt?): Float = refreshUs?.takeIf { it > 0u }?.let { it.toFloat() / MICROS_PER_MS } ?: FALLBACK_PERIOD_MS

    /** The top of the graph for a slowest frame of [slowestMs] on a display of period [periodMs]. */
    fun ceilingMs(slowestMs: Float, periodMs: Float): Float {
        val needed = slowestMs * HEADROOM
        val multiple = MULTIPLES.firstOrNull { it * periodMs >= needed } ?: MAX_MULTIPLE
        return multiple * periodMs
    }

    /** The share of the graph's height a frame of [timeMs] reaches under a top of [ceilingMs], clamped to 0..1. */
    fun heightOf(timeMs: Float, ceilingMs: Float): Float = if (ceilingMs <= 0f) 0f else (timeMs / ceilingMs).coerceIn(0f, 1f)

    /**
     * The graph of [timesUs] (microseconds, oldest first) with [hitchFlags] (one per time), in at most [maxColumns] columns:
     * when there are more frames than columns each column takes the slowest frame of its group and shows a hitch if any frame
     * of the group was one, so no spike is lost.
     */
    fun model(timesUs: List<UInt>, hitchFlags: List<Boolean>, refreshUs: UInt?, maxColumns: Int): FrameGraphModel {
        val period = periodMs(refreshUs)
        val slowest = (timesUs.maxOrNull() ?: 0u).toFloat() / MICROS_PER_MS
        val ceiling = ceilingMs(slowest, period)
        val wanted = maxColumns.coerceAtLeast(1)
        val group = ((timesUs.size + wanted - 1) / wanted).coerceAtLeast(1)
        val columns = if (timesUs.isEmpty()) 0 else (timesUs.size + group - 1) / group
        val heights = FloatArray(columns)
        val hitches = BooleanArray(columns)
        for (i in timesUs.indices) {
            val column = i / group
            heights[column] = maxOf(heights[column], heightOf(timesUs[i].toFloat() / MICROS_PER_MS, ceiling))
            if (hitchFlags.getOrElse(i) { false }) hitches[column] = true
        }
        return FrameGraphModel(ceiling, heights, hitches, heightOf(period, ceiling), period)
    }
}
