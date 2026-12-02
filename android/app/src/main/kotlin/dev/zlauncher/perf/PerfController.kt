package dev.zlauncher.perf

import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.PerfLive
import dev.zlauncher.core.nativecore.PerfReading
import dev.zlauncher.core.nativecore.PerfRecentFrames
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import dev.zlauncher.core.nativecore.PerfStart
import dev.zlauncher.pods.builtin.perf.PerfLevels
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

/** What the sampler is doing now. */
enum class PerfMode {
    /** Nothing: no game is being measured. */
    IDLE,

    /** Reading for the live view only; nothing is stored. */
    LIVE,

    /** Reading and storing a recording. */
    RECORDING,
}

/** Keeps the process in the foreground for the length of a recording or a live view (a service with a notification). */
interface PerfForeground {
    /** Starts, or updates, the foreground state; [recording] says which of the two the notification shows. */
    fun start(recording: Boolean)

    /** Ends it. */
    fun stop()
}

/** The two clocks of the controller: [elapsedMs] for the pacing of the readings, [nowSeconds] for the wall time of a run. */
class PerfClocks(
    /** Milliseconds of a monotonic clock. */
    val elapsedMs: () -> Long,
    /** Seconds since the Unix epoch. */
    val nowSeconds: () -> Long,
)

/** The game being played, as the controller remembers it for the length of the session. */
private data class PerfGame(val id: Long, val emulator: String?)

/**
 * Starts and stops the sampling around a game session (`docs/spec/perf.md` sections 1 and 7, `docs/PIANO-POD.md`). The game
 * started with "always" on is recorded; with the overlay on it is only watched; otherwise nothing runs and "record this
 * session" can start it later. The work happens on [scope], whose dispatcher is a thread of low priority; the transitions
 * are serialised, so a start never overlaps the end of the run before it. The newest [PerfLive] is in [live] for the overlay
 * and the second screen.
 */
class PerfController(
    private val backend: PerfBackend,
    private val sources: (PerfSamplerPlan) -> ReadingSource,
    private val foreground: PerfForeground,
    private val scope: CoroutineScope,
    private val liveWanted: suspend () -> Boolean,
    private val clocks: PerfClocks,
) {
    /** Serialises the transitions. */
    private val gate = Mutex()

    /** What runs now. */
    private val modeState = MutableStateFlow(PerfMode.IDLE)

    /** The newest reading's values. */
    private val liveState = MutableStateFlow<PerfLive?>(null)

    /** The latest individual frame times, for the stutter graph; only kept while the view is watched and the level draws a graph. */
    private val recentState = MutableStateFlow<PerfRecentFrames?>(null)

    /** The detail level of the overlay; the core's choice is read when a game starts. */
    private val levelState = MutableStateFlow(backend.defaultLevel())

    /** Whether the readings that run include Shizuku's. */
    private val privilegedState = MutableStateFlow(false)

    /** The job of the run in progress (cancelling it closes the run), guarded by [gate]. */
    private var run: Job? = null

    /** The game being played, guarded by [gate]. */
    private var game: PerfGame? = null

    /** What the sampler does now. */
    val mode: StateFlow<PerfMode> get() = modeState

    /** The newest reading's values, `null` when nothing runs or nothing came yet. Collecting it makes the sampler hand over every reading. */
    val live: StateFlow<PerfLive?> get() = liveState

    /** The latest frame times (at most the ring of the core), `null` until the first reading of a watched view with a graph. */
    val recent: StateFlow<PerfRecentFrames?> get() = recentState

    /** The detail level of the overlay, 1 to 4 (`docs/spec/perf.md` section 6.1). */
    val level: StateFlow<Int> get() = levelState

    /** Chooses the detail level; the core keeps it. */
    fun setLevel(level: Int) {
        scope.launch { guarded { levelState.value = backend.setLevel(level) } }
    }

    /** Whether the frame and GPU data are being read (Shizuku serves them). */
    val privileged: StateFlow<Boolean> get() = privilegedState

    /** [gameId] started through [emulator]: records it if the user said "always", else only watches when the overlay asks. */
    fun onGameStarted(gameId: Long, emulator: String?) {
        scope.launch {
            gate.withLock {
                stopLocked()
                val current = PerfGame(gameId, emulator)
                game = current
                guarded {
                    levelState.value = backend.level()
                    val record = backend.always(gameId)
                    if (record || liveWanted()) startLocked(current, record)
                }
            }
        }
    }

    /** The launcher is in front again: whatever runs is closed and saved. */
    fun onGameEnded() {
        scope.launch {
            gate.withLock {
                stopLocked()
                game = null
            }
        }
    }

    /** "Only this session": records the game in progress from now on, replacing the live view. */
    fun recordThisSession() {
        scope.launch {
            gate.withLock {
                val current = game
                if (current != null && modeState.value != PerfMode.RECORDING) {
                    stopLocked()
                    guarded { startLocked(current, true) }
                }
            }
        }
    }

    /** Ends the recording in progress (it is saved) and goes back to the live view when the overlay wants it. */
    fun stopRecording() {
        scope.launch {
            gate.withLock {
                val current = game
                if (current != null && modeState.value == PerfMode.RECORDING) {
                    stopLocked()
                    guarded { if (liveWanted()) startLocked(current, false) }
                }
            }
        }
    }

    /** Runs [block]; a refusal of the core ends the attempt without taking the app down. */
    @Suppress("SwallowedException")
    private suspend fun guarded(block: suspend () -> Unit) {
        try {
            block()
        } catch (e: CoreException) {
            resetState()
        }
    }

    /** Back to nothing running. */
    private fun resetState() {
        liveState.value = null
        recentState.value = null
        privilegedState.value = false
        modeState.value = PerfMode.IDLE
    }

    /** Opens the run on the core, starts the foreground service and the sampler loop. */
    private suspend fun startLocked(target: PerfGame, record: Boolean) {
        val plan = backend.plan()
        val interval = backend.intervalMs()
        val source = sources(plan)
        val handle = try {
            backend.start(
                PerfStart(
                    gameId = target.id.takeIf { record }, intervalMs = interval.toUInt(), shizuku = source.privileged,
                    startedAt = clocks.nowSeconds(), record = record,
                ),
            )
        } catch (e: CoreException) {
            source.close()
            throw e
        }
        modeState.value = if (record) PerfMode.RECORDING else PerfMode.LIVE
        privilegedState.value = source.privileged
        foreground.start(record)
        val sampler = PerfSampler(
            source = source, sink = sink(handle), plan = plan, clock = clocks.elapsedMs,
            pickLayer = { list -> target.emulator?.let { backend.pickLayer(list, it) } },
            watched = { liveState.subscriptionCount.value > 0 },
        )
        run = scope.launch {
            try {
                sampler.run(interval)
            } finally {
                withContext(NonCancellable) { finish(sampler, handle, source) }
            }
        }
    }

    /** The sink of the run [handle]: pushes each block to the core and keeps the newest values for the live view. */
    private fun sink(handle: ULong) = object : BlockSink {
        @Suppress("SwallowedException")
        override suspend fun push(block: List<PerfReading>): Boolean = try {
            val result = backend.push(handle, block)
            if (liveState.subscriptionCount.value > 0 && PerfLevels.showsGraph(levelState.value)) {
                recentState.value = backend.recentFrames(handle)
            }
            result.last?.let { liveState.value = it }
            !result.full
        } catch (e: CoreException) {
            false
        }
    }

    /** Closes a run: the readings still held go to the core, the run is saved, the foreground state and the source are let go. */
    @Suppress("SwallowedException")
    private suspend fun finish(sampler: PerfSampler, handle: ULong, source: ReadingSource) {
        try {
            sampler.flush()
            backend.stop(handle, clocks.nowSeconds())
        } catch (e: CoreException) {
            // The run is lost with the error; the state below must still be cleaned up.
        } finally {
            foreground.stop()
            source.close()
            resetState()
        }
    }

    /** Ends the run in progress and waits until it is closed. */
    private suspend fun stopLocked() {
        run?.cancelAndJoin()
        run = null
    }
}
