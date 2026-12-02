package dev.zlauncher

import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import dev.zlauncher.perf.BlockSink
import dev.zlauncher.perf.LayerTracker
import dev.zlauncher.perf.PerfBatcher
import dev.zlauncher.perf.PerfSampler
import dev.zlauncher.perf.ReadingSource
import dev.zlauncher.perf.emptyReading
import dev.zlauncher.perf.latencyGone
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The pacing the tests use: the numbers of `zl-config`, written out so the test needs no native library. */
fun testPlan(block: UInt = 10u, live: UInt = 1u): PerfSamplerPlan = PerfSamplerPlan(
    blockReadings = block, blockMaxMs = 10_000u, liveBlockReadings = live, maxThermalZones = 48u,
    layerGoneAfter = 3u, layerRetryMin = 2u, layerRetryMax = 16u,
)

/** A source that gives scripted answers and counts how it was asked. */
class ScriptedSource(
    override val privileged: Boolean,
    private val latencyOf: (read: Int) -> String? = { "16666666\n1 2 3\n" },
    private val failRead: Boolean = false,
) : ReadingSource {
    /** Times the list of layers was asked for. */
    var layersAsked = 0

    /** The layer each reading was given. */
    val layersUsed = mutableListOf<String?>()

    override fun layers(): String? {
        layersAsked++
        return "list"
    }

    override fun read(tMs: Long, layer: String?): PerfReading {
        check(!failRead) { "the device is gone" }
        layersUsed += layer
        return emptyReading(tMs).copy(latency = latencyOf(layersUsed.size), layer = layer)
    }
}

/** A sink that keeps the blocks and says when to stop. */
class CollectingSink(private val stopAt: Int = Int.MAX_VALUE) : BlockSink {
    /** The blocks handed over, in order. */
    val blocks = mutableListOf<List<PerfReading>>()

    override suspend fun push(block: List<PerfReading>): Boolean {
        blocks += block
        return blocks.size < stopAt
    }
}

/** The rhythm of the blocks, the choice of the layer and the loop of the sampler (`docs/spec/perf.md` sections 2.1, 7, 10). */
class PerfSamplingTest {
    /** A clock the test moves by hand. */
    private var now = 0L

    /** A sampler over [source] and [sink]; [pick] chooses the layer from the list. */
    private fun sampler(
        source: ReadingSource,
        sink: BlockSink,
        plan: PerfSamplerPlan = testPlan(),
        watched: () -> Boolean = { false },
        pick: (String) -> String? = { "L" },
    ) = PerfSampler(source, sink, plan, pick, watched) { now }

    /** Readings go to the core ten at a time, and the rest at the end. */
    @Test
    fun readingsGoInBlocksAndTheRestIsFlushed() = runBlocking {
        val sink = CollectingSink()
        val sampler = sampler(ScriptedSource(privileged = false), sink)
        repeat(25) { sampler.step() }
        assertEquals(listOf(10, 10), sink.blocks.map { it.size })
        sampler.flush()
        assertEquals(listOf(10, 10, 5), sink.blocks.map { it.size })
        sampler.flush()
        assertEquals("nothing left, nothing sent", 3, sink.blocks.size)
    }

    /** The times of the readings count from the start of the sampler. */
    @Test
    fun readingTimesCountFromTheStart() = runBlocking {
        now = 5_000L
        val sink = CollectingSink()
        val sampler = sampler(ScriptedSource(privileged = false), sink, testPlan(block = 3u))
        repeat(3) {
            sampler.step()
            now += 1_000L
        }
        assertEquals(listOf(0u, 1000u, 2000u), sink.blocks.single().map { it.tMs })
    }

    /** While somebody watches the live view every reading goes through, so the overlay follows it. */
    @Test
    fun aWatchedViewGetsEveryReading() = runBlocking {
        var watched = false
        val sink = CollectingSink()
        val sampler = sampler(ScriptedSource(privileged = false), sink, watched = { watched })
        repeat(3) { sampler.step() }
        assertEquals(0, sink.blocks.size)
        watched = true
        sampler.step()
        assertEquals("the three held and the new one go together", listOf(4), sink.blocks.map { it.size })
        sampler.step()
        assertEquals(listOf(4, 1), sink.blocks.map { it.size })
    }

    /** At a slow interval a block does not wait for ten readings: what has waited the longest allowed goes. */
    @Test
    fun aBlockIsNotHeldPastItsTime() = runBlocking {
        val sink = CollectingSink()
        val sampler = sampler(ScriptedSource(privileged = false), sink)
        for (step in 0 until 4) {
            now = step * 4_000L
            sampler.step()
        }
        assertEquals("at 12 s the oldest reading is 12 s old", listOf(4), sink.blocks.map { it.size })
    }

    /** The sink says the run is full: the step reports it, and the loop ends by itself. */
    @Test
    fun aFullRunStopsTheLoop() = runBlocking {
        val sink = CollectingSink(stopAt = 2)
        val sampler = sampler(ScriptedSource(privileged = false), sink, testPlan(block = 1u))
        assertTrue(sampler.step())
        assertFalse(sampler.step())
        sampler.run(1L)
        assertEquals("run pushed one more block, which said stop", 3, sink.blocks.size)
    }

    /** A source that fails gives a reading with nothing in it, not an exception. */
    @Test
    fun aFailingSourceGivesAnEmptyReading() = runBlocking {
        val sink = CollectingSink()
        val sampler = sampler(ScriptedSource(privileged = false, failRead = true), sink, testPlan(block = 1u))
        assertTrue(sampler.step())
        assertNull(sink.blocks.single().single().latency)
    }

    /** The list of layers is asked once while the layer keeps giving frames. */
    @Test
    fun theLayerListIsAskedOnce() = runBlocking {
        val source = ScriptedSource(privileged = true)
        val sampler = sampler(source, CollectingSink())
        repeat(6) { sampler.step() }
        assertEquals(1, source.layersAsked)
        assertEquals(List(6) { "L" }, source.layersUsed)
    }

    /** Without Shizuku nothing asks for layers. */
    @Test
    fun withoutShizukuNoLayerIsAsked() = runBlocking {
        val source = ScriptedSource(privileged = false)
        val sampler = sampler(source, CollectingSink())
        repeat(4) { sampler.step() }
        assertEquals(0, source.layersAsked)
        assertEquals(List(4) { null }, source.layersUsed)
    }

    /** Three readings in a row without frames drop the layer, and the list is asked again at once. */
    @Test
    fun aLostLayerIsFoundAgain() = runBlocking {
        val source = ScriptedSource(privileged = true, latencyOf = { read -> if (read in 2..4) "16666666\n" else "16666666\n1 2 3\n" })
        val sampler = sampler(source, CollectingSink())
        repeat(6) { sampler.step() }
        assertEquals("asked at the start and once more after the third empty reading", 2, source.layersAsked)
    }

    /** While the game has no layer yet the list is asked less and less often. */
    @Test
    fun theWaitForALayerGrows() = runBlocking {
        val source = ScriptedSource(privileged = true)
        val sampler = sampler(source, CollectingSink(), pick = { null })
        repeat(9) { sampler.step() }
        assertEquals("asked at readings 1, 4 and 9", 3, source.layersAsked)
    }

    /** The tracker alone: the wait doubles up to the longest and starts over once a layer is found. */
    @Test
    fun theTrackerBacksOffAndResets() {
        val tracker = LayerTracker(testPlan())
        var asks = 0
        repeat(40) {
            if (tracker.shouldAskList()) {
                asks++
                tracker.found(null)
            }
        }
        assertEquals("waits 2, 4, 8, 16, 16...: asks at 1, 4, 9, 18, 35", 5, asks)
        tracker.found("L")
        assertEquals("L", tracker.current)
        assertFalse(tracker.shouldAskList())
    }

    /** Text that is nothing, or only the refresh period, says the layer is gone; frames say it is not. */
    @Test
    fun latencyTextTellsWhetherTheLayerIsThere() {
        assertTrue(latencyGone(null))
        assertTrue(latencyGone(""))
        assertTrue(latencyGone("16666666\n"))
        assertFalse(latencyGone("16666666\n1 2 3\n"))
    }

    /** The batcher alone keeps order and empties itself. */
    @Test
    fun theBatcherKeepsOrderAndEmpties() {
        val batcher = PerfBatcher(testPlan(block = 2u))
        assertNull(batcher.add(emptyReading(0), 0L, watched = false))
        val block = batcher.add(emptyReading(1000), 1_000L, watched = false)
        assertEquals(listOf(0u, 1000u), block?.map { it.tMs })
        assertTrue(batcher.drain().isEmpty())
    }
}
