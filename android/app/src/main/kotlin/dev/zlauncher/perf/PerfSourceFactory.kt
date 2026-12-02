package dev.zlauncher.perf

import android.content.Context
import dev.zlauncher.core.nativecore.PerfSamplerPlan
import dev.zlauncher.perf.shizuku.PerfShizuku

/**
 * Builds the source of the readings for a run: always the device's own, and Shizuku's when it is running, allowed and the
 * reading service answers. The service is stopped when the source is closed, at the end of the run. It blocks while the
 * service starts, so it runs on the sampler's thread.
 */
class PerfSourceFactory(private val context: Context, private val shizuku: PerfShizuku) {
    /** The source for a run paced by [plan]. */
    fun create(plan: PerfSamplerPlan): ReadingSource {
        val remote = if (shizuku.ready() && shizuku.service() != null) shizuku.readings else null
        return SystemReadingSource(AndroidReadings(context), remote, plan, onClose = shizuku::release)
    }
}
