package dev.zlauncher

import dev.zlauncher.core.nativecore.PerfDelta
import dev.zlauncher.core.nativecore.PerfFrameStat
import dev.zlauncher.core.nativecore.PerfGraphPoint
import dev.zlauncher.core.nativecore.PerfLive
import dev.zlauncher.core.nativecore.PerfMetric
import dev.zlauncher.core.nativecore.PerfRecentFrames
import dev.zlauncher.core.nativecore.PerfSeries
import dev.zlauncher.core.nativecore.PerfValue
import dev.zlauncher.pods.builtin.perf.FrameTimeScale
import dev.zlauncher.pods.builtin.perf.PerfGap
import dev.zlauncher.pods.builtin.perf.PerfLevels
import dev.zlauncher.pods.builtin.perf.PerfLine
import dev.zlauncher.pods.builtin.perf.PerfRunMath
import dev.zlauncher.pods.builtin.perf.PerfVerdict
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The pure parts of the performance HUD: the scale of the frame-time graph, what each level shows and the numbers of a saved run. */
class PerfHudMathTest {
    /** A reading with these metrics and these stutter counts. */
    private fun live(vararg values: Pair<PerfMetric, Double>, hitches: UInt? = null, total: UInt = 0u) = PerfLive(
        tMs = 0u,
        values = values.map { PerfValue(it.first, it.second) },
        issues = emptyList(),
        hitches = hitches,
        hitchesTotal = total,
    )

    /** The top of the graph is a whole number of refresh periods that holds the slowest frame with some room, and a long frame is clamped. */
    @Test
    fun theScaleFollowsTheRefreshPeriod() {
        val period = FrameTimeScale.periodMs(16_667u)
        assertEquals(16.667f, period, 0.001f)
        assertEquals(2 * period, FrameTimeScale.ceilingMs(16.7f, period), 0.001f)
        assertEquals(3 * period, FrameTimeScale.ceilingMs(40f, period), 0.001f)
        assertEquals(8 * period, FrameTimeScale.ceilingMs(900f, period), 0.001f)
        assertEquals("120 Hz, a 60 fps game: three periods", 25f, FrameTimeScale.ceilingMs(16.7f, FrameTimeScale.periodMs(8_333u)), 0.01f)
        assertEquals(FrameTimeScale.FALLBACK_PERIOD_MS, FrameTimeScale.periodMs(null), 0f)
        assertEquals(FrameTimeScale.FALLBACK_PERIOD_MS, FrameTimeScale.periodMs(0u), 0f)
        assertEquals(1f, FrameTimeScale.heightOf(500f, 50f), 0f)
        assertEquals(0f, FrameTimeScale.heightOf(-1f, 50f), 0f)
        assertEquals(0f, FrameTimeScale.heightOf(10f, 0f), 0f)
    }

    /** Sixty frames, one of them slow: the last column is the tall one and is marked, the reference line is at the refresh period. */
    @Test
    fun aSlowFrameIsATallMarkedColumn() {
        val times = List(59) { 16_667u } + 50_000u
        val flags = List(59) { false } + true
        val model = FrameTimeScale.model(times, flags, 16_667u, 300)
        assertEquals(60, model.heights.size)
        assertEquals(66.668f, model.ceilingMs, 0.01f)
        assertEquals(0.75f, model.heights.last(), 0.001f)
        assertEquals(0.25f, model.referenceHeight, 0.001f)
        assertTrue(model.hitches.last())
        assertEquals(1, model.hitches.count { it })
        assertTrue(model.heights.all { it in 0f..1f })
    }

    /** With more frames than columns each column keeps its slowest frame and its mark: no spike is lost in the reduction. */
    @Test
    fun reducingColumnsKeepsTheSpikes() {
        val times = MutableList(600) { 16_667u }
        times[301] = 40_000u
        val flags = MutableList(600) { it == 301 }
        val model = FrameTimeScale.model(times, flags, 16_667u, 300)
        assertEquals(300, model.heights.size)
        assertTrue(model.hitches[150])
        assertEquals(1, model.hitches.count { it })
        assertEquals(model.heights.maxOrNull()!!, model.heights[150], 0f)
        assertEquals(0, FrameTimeScale.model(emptyList(), emptyList(), null, 300).heights.size)
    }

    /** Every level contains the one before it, and the first two show the frame rate alone. */
    @Test
    fun theLevelsAreNested() {
        assertEquals(listOf(PerfLine.FPS), PerfLevels.linesOf(1))
        assertEquals(listOf(PerfLine.FPS), PerfLevels.linesOf(2))
        assertFalse(PerfLevels.showsGraph(1))
        assertTrue(PerfLevels.showsGraph(2) && PerfLevels.showsGraph(4))
        val three = PerfLevels.linesOf(3)
        val four = PerfLevels.linesOf(4)
        assertTrue(four.containsAll(three) && four.size > three.size)
        assertTrue(three.containsAll(listOf(PerfLine.CPU_LOAD, PerfLine.GPU_LOAD, PerfLine.TEMP_CPU)))
        assertFalse(three.contains(PerfLine.RAM))
        assertTrue(four.containsAll(listOf(PerfLine.RAM, PerfLine.POWER, PerfLine.LOW_1, PerfLine.HITCHES, PerfLine.HEADROOM)))
        assertEquals(four.size, four.toSet().size)
    }

    /** Without Shizuku the frame rate stays, with the reason, and what needs Shizuku is left out; a value is never made up as zero. */
    @Test
    fun aMissingValueIsAGapNotAZero() {
        val reading = live(PerfMetric.POWER_MW to 8000.0, PerfMetric.RAM_USED_MB to 4096.0)
        val panel = PerfLevels.panel(4, reading, null, privileged = false)
        val fps = panel.lines.first { it.line == PerfLine.FPS }
        assertNull(fps.value)
        assertEquals(PerfGap.NEEDS_SHIZUKU, fps.gap)
        assertTrue(panel.needsShizukuHint)
        assertTrue(panel.lines.none { it.line == PerfLine.CPU_LOAD || it.line == PerfLine.GPU_LOAD || it.line == PerfLine.HITCHES })
        assertEquals(8000.0, panel.lines.first { it.line == PerfLine.POWER }.value!!, 0.0)
        val unreadable = panel.lines.first { it.line == PerfLine.TEMP_CPU }
        assertNull(unreadable.value)
        assertEquals(PerfGap.NOT_READABLE, unreadable.gap)
        assertTrue(panel.lines.all { it.value != 0.0 })
        val served = PerfLevels.panel(4, reading, null, privileged = true)
        assertEquals(PerfGap.NOT_READABLE, served.lines.first { it.line == PerfLine.FPS }.gap)
        assertTrue(served.lines.any { it.line == PerfLine.CPU_LOAD && it.gap == PerfGap.NOT_READABLE })
        assertFalse(served.needsShizukuHint)
        assertFalse("no Shizuku, no frames: an empty graph would only take room", panel.graph)
        assertTrue(served.graph)
        assertFalse("level 1 has no graph", PerfLevels.panel(1, reading, null, privileged = true).graph)
    }

    /** The stutter count and the 1% low come from the reading and the recent frames, and only when those have them. */
    @Test
    fun theStutterFiguresComeFromTheCore() {
        val withFrames = live(PerfMetric.FPS to 58.0, hitches = 2u, total = 7u)
        val recent = PerfRecentFrames(refreshUs = 16_667u, timesUs = listOf(16_667u), hitchFlags = listOf(false), low1Us = 25_000u)
        assertEquals(7.0, PerfLevels.valueOf(PerfLine.HITCHES, withFrames, recent)!!, 0.0)
        assertEquals(40.0, PerfLevels.valueOf(PerfLine.LOW_1, withFrames, recent)!!, 0.0001)
        val noFrames = live(PerfMetric.POWER_MW to 5000.0)
        assertNull("no frames, no count (a zero would say the game did not stutter)", PerfLevels.valueOf(PerfLine.HITCHES, noFrames, recent))
        assertNull(PerfLevels.valueOf(PerfLine.LOW_1, withFrames, recent.copy(low1Us = null)))
        assertNull(PerfLevels.valueOf(PerfLine.FPS, null, null))
    }

    /** The level button goes up one and wraps; the names are distinct. */
    @Test
    fun theLevelButtonWraps() {
        val choices = listOf(1, 2, 3, 4)
        assertEquals(listOf(2, 3, 4, 1), choices.map { PerfLevels.next(it, choices) })
        assertEquals(3, PerfLevels.next(2, listOf(4, 3, 1)))
        assertEquals(5, PerfLevels.next(5, emptyList()))
        assertEquals(4, choices.map { PerfLevels.nameOf(it) }.toSet().size)
    }

    /** A saved series of three points: a good one, one with no data and one with stutters. */
    private fun series() = PerfSeries(
        intervalMs = 1000u,
        durationMs = 3000u,
        metrics = listOf(PerfMetric.FPS, PerfMetric.FRAME_TIME_MAX_MS),
        points = listOf(
            PerfGraphPoint(0u, listOf(60.0, 16.0), 0u),
            PerfGraphPoint(1000u, listOf(null, null), 0u),
            PerfGraphPoint(2000u, listOf(30.0, 80.0), 2u),
        ),
    )

    /** The charts of a run keep the gap, mark the points with stutters and have a scale of whole steps. */
    @Test
    fun theChartsOfARun() {
        val fps = PerfRunMath.fpsChart(series())
        assertEquals(listOf(60f, null, 30f), fps.values)
        assertArrayEquals(booleanArrayOf(false, false, true), fps.hitches)
        assertEquals(60f, fps.ceiling, 0f)
        val slowest = PerfRunMath.slowestChart(series())
        assertEquals(listOf(16f, null, 80f), slowest.values)
        assertEquals(80f, slowest.ceiling, 0f)
        assertEquals("an empty chart still has a scale", 30f, PerfRunMath.niceCeiling(0f, 30f), 0f)
        val without = PerfRunMath.chart(series().copy(metrics = emptyList()), PerfMetric.FPS, 30f)
        assertTrue(without.values.all { it == null })
        assertNotNull(without.hitches)
    }

    /** More frames per second is better, more milliseconds or stutters is worse, and a tiny change is no change. */
    @Test
    fun theVerdictOfAComparison() {
        fun delta(diff: Double?, pct: Double?) = PerfDelta(a = 50.0, b = 60.0, diff = diff, diffPct = pct)
        assertEquals(PerfVerdict.BETTER, PerfRunMath.verdict(PerfFrameStat.FPS_AVG, delta(10.0, 20.0)))
        assertEquals(PerfVerdict.WORSE, PerfRunMath.verdict(PerfFrameStat.FPS_LOW1, delta(-5.0, -10.0)))
        assertEquals(PerfVerdict.WORSE, PerfRunMath.verdict(PerfFrameStat.HITCHES, delta(3.0, 50.0)))
        assertEquals(PerfVerdict.BETTER, PerfRunMath.verdict(PerfFrameStat.FRAME_TIME_MAX_MS, delta(-10.0, -25.0)))
        assertEquals(PerfVerdict.SAME, PerfRunMath.verdict(PerfFrameStat.FPS_AVG, delta(0.1, 0.2)))
        assertEquals(PerfVerdict.SAME, PerfRunMath.verdict(PerfFrameStat.FPS_AVG, delta(null, null)))
        assertEquals(PerfVerdict.WORSE, PerfRunMath.verdict(PerfFrameStat.HITCHES, delta(2.0, null)))
        assertEquals("+20%", PerfRunMath.percentText(delta(10.0, 20.0)))
        assertEquals("-10%", PerfRunMath.percentText(delta(-5.0, -10.0)))
        assertNull(PerfRunMath.percentText(delta(2.0, null)))
    }
}
