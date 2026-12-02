package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.PerfLive
import dev.zlauncher.core.nativecore.PerfMetric
import dev.zlauncher.core.nativecore.PerfPush
import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfStart
import dev.zlauncher.core.nativecore.PerfValue
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.core.nativecore.perfDefaultLevel
import dev.zlauncher.core.nativecore.perfLevelChoices
import dev.zlauncher.core.nativecore.perfPickLayer
import dev.zlauncher.core.nativecore.perfSamplerPlan
import dev.zlauncher.perf.BlockSink
import dev.zlauncher.perf.PerfSampler
import dev.zlauncher.perf.ReadingSource
import dev.zlauncher.perf.emptyReading
import dev.zlauncher.perf.pickLayerOrNull
import dev.zlauncher.pods.builtin.perf.PerfLevels
import dev.zlauncher.pods.builtin.perf.PerfLine
import dev.zlauncher.pods.builtin.perf.PerfLiveText
import dev.zlauncher.pods.builtin.perf.PerfRunMath
import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The readings of the sampler through the real Rust library, with the texts of `fixtures/perf`, and what the overlay shows of them. */
class PerfCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** The shared fixtures folder. */
    private val fixtures = File(checkNotNull(System.getProperty("zl.fixturesDir")), "perf")

    /** A file of `fixtures/perf`. */
    private fun fixture(name: String): String = File(fixtures, name).readText()

    /** A source that reads the fixtures one after the other, as a device would hand them over: three seconds of a game. */
    private class FixtureSource(private val frames: List<String>, private val stats: List<String>) : ReadingSource {
        override val privileged: Boolean = true

        override fun layers(): String = "list"

        override fun read(tMs: Long, layer: String?): PerfReading {
            val i = (tMs / MS_PER_STEP).toInt()
            return emptyReading(tMs).copy(layer = layer, latency = frames[i], procStat = stats[i], batteryMa = -2000, batteryMv = 4000)
        }
    }

    /** A sink that hands the blocks to the real core. */
    private class CoreSink(private val core: Core, private val handle: ULong) : BlockSink {
        /** The last answer of the core. */
        var last: PerfPush? = null

        override suspend fun push(block: List<PerfReading>): Boolean {
            last = core.perfPush(handle, block)
            return last?.full != true
        }
    }

    /** A library with one game; the core and the game's id. */
    private fun library(): Pair<Core, Long> {
        val dir = Files.createTempDirectory("zl-perf-test").toFile()
        File(dir, "Games/gba").apply { mkdirs() }.let { File(it, "Alpha.gba").writeText("x") }
        val core = Core(File(dir, "data").path)
        core.addRoot(File(dir, "Games").path, null)
        core.scan(Quiet)
        return core to core.games("gba").single().id
    }

    /** Three readings gathered by the sampler in blocks of two reach the core, which counts each frame once and saves the run. */
    @Test
    fun theSamplerFeedsTheCore() = runBlocking {
        val (core, game) = library()
        val frames = listOf("latency_seq_1.txt", "latency_seq_2.txt", "latency_seq_3.txt").map(::fixture)
        val stats = listOf("proc_stat_a.txt", "proc_stat_b.txt", "proc_stat_b.txt").map(::fixture)
        val plan = perfSamplerPlan().copy(blockReadings = 2u)
        val handle = core.perfStart(PerfStart(gameId = game, intervalMs = 1000u, shizuku = true, startedAt = 10_000L, record = true))
        val sink = CoreSink(core, handle)
        var clock = 0L
        val sampler = PerfSampler(FixtureSource(frames, stats), sink, plan, { "SurfaceView[game]@0(BLAST)#0" }, { false }, { clock })
        repeat(3) {
            sampler.step()
            clock += MS_PER_STEP
        }
        sampler.flush()
        val info = checkNotNull(core.perfStop(handle, 10_003L))
        assertEquals(3u, info.samples)
        assertEquals(120uL, info.frames)
        assertTrue(info.complete && info.shizuku)
        assertEquals(1, core.perfRuns(game).size)
        val live = checkNotNull(sink.last?.last)
        assertEquals(8000.0, PerfLiveText.valueOf(live, PerfMetric.POWER_MW))
        assertTrue(checkNotNull(PerfLiveText.fps(live)) in 55.0..62.0)
    }

    /** The interval the user picks is kept by the core and an odd value is brought to a valid one. */
    @Test
    fun theIntervalIsKeptByTheCore() {
        val (core, _) = library()
        assertEquals(1000u, core.perfIntervalMs())
        assertEquals(2000u, core.setPerfIntervalMs(2000u))
        assertEquals(2000u, core.perfIntervalMs())
        assertEquals(500u, core.setPerfIntervalMs(300u))
    }

    /** The layer of the emulator comes from the list, and a list without it is an error with a code, which the backend turns into "none yet". */
    @Test
    fun theLayerComesFromTheList() {
        val layer = perfPickLayer(fixture("layers_list.txt"), "com.aethersx2.android")
        assertTrue(layer.startsWith("SurfaceView[com.aethersx2.android/"))
        val gone = runCatching { perfPickLayer(fixture("layers_other_app.txt"), "org.x.y") }.exceptionOrNull()
        assertTrue(gone is CoreException.Data)
        assertNull(pickLayerOrNull(fixture("layers_other_app.txt"), "org.x.y"))
        assertEquals(layer, pickLayerOrNull(fixture("layers_list.txt"), "com.aethersx2.android"))
    }

    /** The pacing handed to the app is the one of `zl-config`, and consistent. */
    @Test
    fun thePlanIsConsistent() {
        val plan = perfSamplerPlan()
        assertTrue(plan.blockReadings >= plan.liveBlockReadings && plan.liveBlockReadings >= 1u)
        assertTrue(plan.layerRetryMin <= plan.layerRetryMax && plan.layerGoneAfter >= 1u)
    }

    /** The overlay shows what the reading has, in its order, and a missing value as a dash and not a zero. */
    @Test
    fun theOverlayShowsOnlyWhatIsThere() {
        val live = PerfLive(
            tMs = 0u,
            values = listOf(
                PerfValue(PerfMetric.FPS, 59.6), PerfValue(PerfMetric.TEMP_BATTERY, 36.0), PerfValue(PerfMetric.TEMP_CPU, 48.4),
                PerfValue(PerfMetric.POWER_MW, 8000.0),
            ),
            issues = emptyList(),
            hitches = null,
            hitchesTotal = 0u,
        )
        assertEquals(48.4, PerfLiveText.hottestC(live)!!, 0.0)
        assertEquals("60", PerfLiveText.whole(PerfLiveText.fps(live)))
        assertEquals("--", PerfLiveText.whole(PerfLiveText.fps(null)))
    }

    /** A reading of the fixtures at [tMs], from the layer of the game. */
    private fun frameReading(tMs: Long, frames: String): PerfReading =
        emptyReading(tMs).copy(layer = "SurfaceView[game]@0(BLAST)#0", latency = fixture(frames), procStat = fixture("proc_stat_b.txt"))

    /** The level is the core's, the live view hands out the recent frame times one reading at a time, and a recording counts its stutters. */
    @Test
    fun theLevelTheRecentFramesAndTheStuttersComeFromTheRealCore() {
        val (core, game) = library()
        assertEquals(listOf(1u, 2u, 3u, 4u), perfLevelChoices())
        assertEquals(perfDefaultLevel(), core.perfLevel())
        assertEquals(4u, core.setPerfLevel(4u))
        assertEquals(4u, core.setPerfLevel(40u))
        val handle = core.perfStart(PerfStart(gameId = null, intervalMs = 1000u, shizuku = true, startedAt = 1L, record = false))
        listOf("latency_seq_1.txt", "latency_seq_2.txt").forEachIndexed { i, name ->
            core.perfPush(handle, listOf(frameReading(i * MS_PER_STEP, name)))
        }
        val few = core.perfRecentFrames(handle)
        assertEquals(60, few.timesUs.size)
        assertEquals(few.timesUs.size, few.hitchFlags.size)
        assertEquals(8_333u, few.refreshUs)
        assertNull("sixty frames are too few for a 1% low", few.low1Us)
        val push = core.perfPush(handle, listOf(frameReading(2 * MS_PER_STEP, "latency_seq_3.txt")))
        val recent = core.perfRecentFrames(handle)
        assertEquals(120, recent.timesUs.size)
        assertNotNull(recent.low1Us)
        val live = checkNotNull(push.last)
        val panel = PerfLevels.panel(4, live, recent, privileged = true)
        assertTrue(checkNotNull(panel.lines.first { it.line == PerfLine.LOW_1 }.value) in 1.0..200.0)
        assertNotNull(panel.lines.first { it.line == PerfLine.HITCHES }.value)
        assertNull(core.perfStop(handle, 5L))
        val run = core.perfStart(PerfStart(gameId = game, intervalMs = 1000u, shizuku = true, startedAt = 10_000L, record = true))
        listOf("latency_seq_1.txt", "latency_seq_2.txt", "latency_seq_3.txt").forEachIndexed { i, name ->
            core.perfPush(run, listOf(frameReading(i * MS_PER_STEP, name)))
        }
        val info = checkNotNull(core.perfStop(run, 10_003L))
        val stuttered = checkNotNull(info.hitches)
        val series = core.perfRunSeries(info.id, 10u)
        assertEquals(stuttered, series.points.sumOf { it.hitches })
        assertEquals(stuttered, checkNotNull(core.perfRunStats(info.id).frames.hitches))
        val chart = PerfRunMath.fpsChart(series)
        assertEquals(3, chart.values.size)
        assertTrue(chart.values.filterNotNull().all { it in 1f..chart.ceiling })
    }

    /** The numbers of the fixtures. */
    private companion object {
        /** Milliseconds between two readings of the fixture source. */
        const val MS_PER_STEP = 1_000L
    }
}
