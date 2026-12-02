package dev.zlauncher.perf

import android.content.Context
import android.os.Process
import android.os.SystemClock
import android.util.Log
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.perf.shizuku.PerfShizuku
import dev.zlauncher.pods.builtin.perf.PERF_OVERLAY_ID
import dev.zlauncher.pods.builtin.perf.PerfPod
import dev.zlauncher.pods.overlayKey
import dev.zlauncher.saves.shizuku.ShizukuClient
import java.util.concurrent.Executors
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher

/** Milliseconds in a second. */
private const val MILLIS = 1000L

/** Tag of the log lines about the sampling. */
private const val TAG = "ZlPerf"

/** Name of the thread the sampling runs on. */
private const val THREAD_NAME = "zl-perf"

/**
 * The scope of the sampling: one thread of background priority, so the readings never compete with the game for a core
 * (`docs/spec/perf.md` section 10). A failure that escapes is logged and does not take the app down.
 */
private fun samplerScope(): CoroutineScope {
    val thread = Executors.newSingleThreadExecutor { task ->
        Thread({
            Process.setThreadPriority(Process.THREAD_PRIORITY_BACKGROUND)
            task.run()
        }, THREAD_NAME)
    }
    val handler = CoroutineExceptionHandler { _, error -> Log.w(TAG, "performance sampling failed", error) }
    return CoroutineScope(SupervisorJob() + thread.asCoroutineDispatcher() + handler)
}

/** Whether the live view should run for a game: the overlays are on and the Performance overlay is among them. */
private suspend fun liveWanted(core: CoreProvider): Boolean {
    val key = overlayKey(PerfPod.POD_ID, PERF_OVERLAY_ID)
    return core.call { it.overlaysEnabled() && it.overlayChoices(listOf(key)).any { choice -> choice.on } }
}

/** The controller of the sampling, wired to the core, the device and Shizuku. */
fun createPerfController(context: Context, core: CoreProvider, shizuku: ShizukuClient): PerfController = PerfController(
    backend = CorePerfBackend(core),
    sources = PerfSourceFactory(context, PerfShizuku(context, shizuku))::create,
    foreground = ServicePerfForeground(context),
    scope = samplerScope(),
    liveWanted = { liveWanted(core) },
    clocks = PerfClocks(elapsedMs = SystemClock::elapsedRealtime, nowSeconds = { System.currentTimeMillis() / MILLIS }),
)
