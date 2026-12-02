package dev.zlauncher

import dev.zlauncher.core.nativecore.PerfLive
import dev.zlauncher.core.nativecore.PerfMetric
import dev.zlauncher.core.nativecore.PerfPush
import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfRunInfo
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import dev.zlauncher.core.nativecore.PerfStart
import dev.zlauncher.core.nativecore.PerfValue
import dev.zlauncher.perf.PerfBackend
import dev.zlauncher.perf.PerfController
import dev.zlauncher.perf.PerfForeground
import dev.zlauncher.perf.PerfMode
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** A core that remembers what it was told. */
private class FakeBackend(private val plan: PerfSamplerPlan, var always: Boolean = false, private val fullAtFirstPush: Boolean = false) : PerfBackend {
    /** The runs started. */
    val starts = CopyOnWriteArrayList<PerfStart>()

    /** The readings pushed, block by block. */
    val pushes = CopyOnWriteArrayList<List<PerfReading>>()

    /** The runs ended. */
    val stops = CopyOnWriteArrayList<ULong>()

    /** Times the choice "always" was asked. */
    val alwaysAsked = AtomicInteger()

    override fun plan(): PerfSamplerPlan = plan

    override suspend fun intervalMs(): Long = 5L

    override suspend fun always(gameId: Long): Boolean {
        alwaysAsked.incrementAndGet()
        return always
    }

    override suspend fun start(start: PerfStart): ULong {
        starts += start
        return starts.size.toULong()
    }

    override suspend fun push(handle: ULong, block: List<PerfReading>): PerfPush {
        pushes += block
        val live = PerfLive(tMs = block.last().tMs, values = listOf(PerfValue(PerfMetric.FPS, 60.0)), issues = emptyList())
        return PerfPush(accepted = block.size.toUInt(), last = live, issues = emptyList(), full = fullAtFirstPush)
    }

    override suspend fun stop(handle: ULong, endedAt: Long): PerfRunInfo? {
        stops += handle
        return null
    }

    override fun pickLayer(list: String, packageName: String): String? = null
}

/** A foreground state that counts. */
private class FakeForeground : PerfForeground {
    /** The starts, with whether each was a recording. */
    val starts = CopyOnWriteArrayList<Boolean>()

    /** Times it was ended. */
    val stops = AtomicInteger()

    override fun start(recording: Boolean) {
        starts += recording
    }

    override fun stop() {
        stops.incrementAndGet()
    }
}

/** The start, the live view and the end of a measured game session. */
class PerfControllerTest {
    /** The scope the controller works on, cancelled after each test. */
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** Whether the overlay wants the live view. */
    private var wantLive = false

    @After
    fun tearDown() {
        scope.coroutineContext[kotlinx.coroutines.Job]?.cancel()
    }

    /** A controller over [backend] with a source that reads nothing. */
    private fun controller(backend: FakeBackend, foreground: FakeForeground): PerfController = PerfController(
        backend = backend,
        sources = { plan -> dev.zlauncher.perf.SystemReadingSource(IdleDevice, null, plan) },
        foreground = foreground,
        scope = scope,
        liveWanted = { wantLive },
        clocks = dev.zlauncher.perf.PerfClocks(elapsedMs = { System.nanoTime() / NANOS_PER_MS }, nowSeconds = { 1_000L }),
    )

    /** Waits up to five seconds for [condition]. */
    private fun await(what: String, condition: () -> Boolean) {
        val limit = System.currentTimeMillis() + WAIT_MS
        while (!condition() && System.currentTimeMillis() < limit) Thread.sleep(POLL_MS)
        assertTrue("timed out waiting for $what", condition())
    }

    /** A game with "always" on is recorded from its start, and what was read is handed over and closed when the launcher is back. */
    @Test
    fun anAlwaysGameIsRecordedAndClosed() {
        val backend = FakeBackend(testPlan(block = 3u), always = true)
        val foreground = FakeForeground()
        val perf = controller(backend, foreground)
        perf.onGameStarted(7L, "org.emu")
        await("the recording") { perf.mode.value == PerfMode.RECORDING }
        val start = backend.starts.single()
        assertEquals(listOf<Any?>(7L, true, 5u), listOf(start.gameId, start.record, start.intervalMs))
        assertEquals(listOf(true), foreground.starts)
        await("some readings") { backend.pushes.isNotEmpty() }
        perf.onGameEnded()
        await("the end") { perf.mode.value == PerfMode.IDLE && backend.stops.isNotEmpty() }
        assertEquals(1, backend.stops.size)
        assertEquals(1, foreground.stops.get())
        assertTrue("everything read was handed over", backend.pushes.sumOf { it.size } >= 3)
        assertNull(perf.live.value)
    }

    /** Without "always" and without the overlay nothing runs: no service, no run. */
    @Test
    fun nothingRunsUnlessAskedFor() {
        val backend = FakeBackend(testPlan())
        val foreground = FakeForeground()
        val perf = controller(backend, foreground)
        perf.onGameStarted(7L, "org.emu")
        await("the choice to be read") { backend.alwaysAsked.get() == 1 }
        perf.onGameEnded()
        assertEquals(PerfMode.IDLE, perf.mode.value)
        assertTrue(backend.starts.isEmpty() && foreground.starts.isEmpty())
    }

    /** With the overlay on, the game is only watched: no game id, not stored. */
    @Test
    fun theOverlayAsksForALiveView() {
        wantLive = true
        val backend = FakeBackend(testPlan(block = 1u))
        val perf = controller(backend, FakeForeground())
        perf.onGameStarted(7L, "org.emu")
        await("the live view") { perf.mode.value == PerfMode.LIVE }
        val start = backend.starts.single()
        assertEquals(listOf<Any?>(null, false), listOf(start.gameId, start.record))
        await("the first values") { perf.live.value != null }
        assertEquals(60.0, perf.live.value?.values?.single()?.value ?: 0.0, 0.0)
        perf.onGameEnded()
        await("the end") { perf.mode.value == PerfMode.IDLE }
    }

    /** "Only this session": the live view is closed and a recording of the same game takes its place; stopping returns to the live view. */
    @Test
    fun recordingJustThisSession() {
        wantLive = true
        val backend = FakeBackend(testPlan(block = 1u))
        val foreground = FakeForeground()
        val perf = controller(backend, foreground)
        perf.onGameStarted(9L, "org.emu")
        await("the live view") { perf.mode.value == PerfMode.LIVE }
        perf.recordThisSession()
        await("the recording") { perf.mode.value == PerfMode.RECORDING }
        assertEquals(listOf(false, true), backend.starts.map { it.record })
        assertEquals(9L, backend.starts.last().gameId)
        assertEquals("the live view was closed first", 1, backend.stops.size)
        perf.stopRecording()
        await("the live view again") { perf.mode.value == PerfMode.LIVE && backend.starts.size == 3 }
        assertEquals(listOf(false, true, false), backend.starts.map { it.record })
        perf.onGameEnded()
        await("the end") { perf.mode.value == PerfMode.IDLE && backend.stops.size == 3 }
        assertEquals(listOf(false, true, false), foreground.starts)
    }

    /** A run the core says is full ends by itself: it is closed, saved, and the state goes back to idle. */
    @Test
    fun aFullRunClosesItself() {
        val backend = FakeBackend(testPlan(block = 1u), always = true, fullAtFirstPush = true)
        val foreground = FakeForeground()
        val perf = controller(backend, foreground)
        perf.onGameStarted(7L, "org.emu")
        await("the run to close") { backend.stops.isNotEmpty() && perf.mode.value == PerfMode.IDLE }
        assertEquals(1, foreground.stops.get())
        assertFalse(perf.privileged.value)
    }

    /** Ending a game that was never measured does nothing. */
    @Test
    fun endingWithoutARunIsHarmless() {
        val backend = FakeBackend(testPlan())
        val perf = controller(backend, FakeForeground())
        perf.onGameEnded()
        perf.recordThisSession()
        Thread.sleep(IDLE_CHECK_MS)
        assertEquals(PerfMode.IDLE, perf.mode.value)
        assertTrue(backend.starts.isEmpty())
    }

    /** The numbers of the waits. */
    private companion object {
        /** Nanoseconds in a millisecond. */
        const val NANOS_PER_MS = 1_000_000L

        /** How long a wait lasts at most, ms. */
        const val WAIT_MS = 5_000L

        /** How often a wait looks again, ms. */
        const val POLL_MS = 5L

        /** How long a test lets nothing happen before saying nothing did, ms. */
        const val IDLE_CHECK_MS = 100L
    }
}

/** A device that reads nothing: every part is absent. */
private object IdleDevice : dev.zlauncher.perf.DeviceReadings {
    override fun battery(): dev.zlauncher.perf.BatteryParts = dev.zlauncher.perf.BatteryParts.NONE

    override fun headroomMilli(): Int? = null

    override fun files(maxZones: Int): dev.zlauncher.perf.RawSample = dev.zlauncher.perf.RawSample()

    override fun meminfoFallback(): String? = null
}
