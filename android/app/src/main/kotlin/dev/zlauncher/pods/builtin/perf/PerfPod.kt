package dev.zlauncher.pods.builtin.perf

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.pods.PodSlot

/**
 * The built-in Performance Pod (RF-91 to RF-93, `docs/spec/perf.md`): frames per second, the graph of the frame times, loads,
 * temperatures and power of the game in progress, read from the system and the compositor and never from inside the game. It
 * declares the overlay (over the game, or the dashboard of the second display), a settings section for the interval and the detail
 * level, and a tab on the game's sheet with its recordings, their charts and the comparison. The sampling itself is the
 * application's [dev.zlauncher.perf.PerfController], which the overlay reads.
 */
class PerfPod : Pod {
    override val id: String = POD_ID
    override val icon: ImageVector = Icons.Rounded.Speed

    override fun title(context: Context): String = context.getString(R.string.pod_perf_title)

    override fun slots(): List<PodSlot> = listOf(perfOverlay())

    override fun slots(context: Context): List<PodSlot> = slots() + listOf(
        PodSlot.SettingsSection(context.getString(R.string.pod_perf_settings_title), PodRoute(ROUTE_SETTINGS)),
        PodSlot.GameTab(
            label = context.getString(R.string.pod_perf_tab),
            condition = { true },
            content = { host, game -> PerfTab(host, game) },
        ),
    )

    @Composable
    override fun Content(host: PodHost, route: PodRoute) {
        PerfSettingsScreen(host)
    }

    /** What the Pod is called in the registry, and its routes. */
    companion object {
        /** The id of the Pod. */
        const val POD_ID = "builtin.perf"

        /** Route of the settings screen (interval and detail level). */
        const val ROUTE_SETTINGS = "settings"
    }
}
