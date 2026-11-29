package dev.zlauncher.pods.builtin.captures

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.pods.PodSlot

/**
 * The built-in Captures Pod (RF-66): a tab on the game's sheet with the screenshots and videos taken while the game ran,
 * found in the capture folders of Android and matched with the sessions by the core, and a gallery of all of them from
 * the Start menu, grouped by game, console or day. A shows one full size; there it becomes the game's background, is
 * marked, or is deleted.
 */
class CapturesPod : Pod {
    override val id: String = POD_ID
    override val icon: ImageVector = Icons.Rounded.PhotoLibrary

    override fun title(context: Context): String = context.getString(R.string.pod_captures_title)

    override fun slots(context: Context): List<PodSlot> = listOf(
        PodSlot.GameTab(
            label = context.getString(R.string.pod_captures_tab),
            condition = { true },
            content = { host, game -> CapturesTab(host, game) },
        ),
        PodSlot.StartMenu(context.getString(R.string.pod_captures_title), Icons.Rounded.PhotoLibrary, PodRoute("main")),
    )

    @Composable
    override fun Content(host: PodHost, route: PodRoute) {
        CapturesGallery(host)
    }

    /** What the Pod is called in the registry. */
    companion object {
        /** The id of the Pod. */
        const val POD_ID = "builtin.captures"
    }
}
