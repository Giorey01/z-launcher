package dev.zlauncher.pods.builtin.perf

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodSlot

/**
 * The built-in Performance Pod (RF-91, RF-93, `docs/spec/perf.md`): frames per second, loads, temperatures and power of the
 * game in progress, read from the system and the compositor and never from inside the game. For now it declares the overlay;
 * the sampling itself is the application's [dev.zlauncher.perf.PerfController], which the overlay reads. The tab with the
 * recordings, the graph and the comparison come later.
 */
class PerfPod : Pod {
    override val id: String = POD_ID
    override val icon: ImageVector = Icons.Rounded.Speed

    override fun title(context: Context): String = context.getString(R.string.pod_perf_title)

    override fun slots(): List<PodSlot> = listOf(perfOverlay())

    /** What the Pod is called in the registry. */
    companion object {
        /** The id of the Pod. */
        const val POD_ID = "builtin.perf"
    }
}
