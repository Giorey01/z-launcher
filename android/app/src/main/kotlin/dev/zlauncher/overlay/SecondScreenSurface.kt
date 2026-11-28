package dev.zlauncher.overlay

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.pods.OverlaySession

/**
 * The free display of a dual-screen handheld (`docs/spec/overlay.md` §4). While [showing], the display the game does not
 * run on draws the dashboard of [OverlayDashboard] in place of the hero area or the now playing screen. The pad stays with
 * the game: the dashboard takes touch, and [focused] (the Quick Settings tile, later the pad shortcut) gives it the pad
 * until B hands it back.
 */
class SecondScreenSurface(private val content: OverlayContent) : OverlaySurface {
    override val kind: SurfaceKind = SurfaceKind.SECOND_SCREEN

    /** The display the game runs on; the dashboard is drawn on any other one. */
    private var gameDisplay by mutableIntStateOf(NO_DISPLAY)

    /** Whether the dashboard replaces what the free display shows. */
    var showing by mutableStateOf(false)
        private set

    /** Whether the dashboard has the input focus, so the pad moves on it instead of in the game. */
    var focused by mutableStateOf(false)
        private set

    /** The key of the overlay whose expanded view is open, `null` for the dashboard. */
    var expandedKey by mutableStateOf<String?>(null)
        private set

    /** The overlays and the game the dashboard draws. */
    val data: OverlayContent get() = content

    /** Whether the display [displayId] shows the dashboard: it is on, and the game runs on another display. */
    fun shownOn(displayId: Int): Boolean = showing && displayId != gameDisplay

    /** Opens the expanded view of the overlay [key]. */
    fun expand(key: String) {
        expandedKey = key
    }

    /** Back to the compact views. */
    fun collapse() {
        expandedKey = null
    }

    override fun open(session: OverlaySession) {
        gameDisplay = session.displayId
        expandedKey = null
        focused = false
        showing = true
    }

    override fun close() {
        showing = false
        focused = false
        expandedKey = null
        gameDisplay = NO_DISPLAY
    }

    override fun reveal() {
        focused = true
    }

    override fun back(): Boolean = when {
        expandedKey != null -> true.also { collapse() }
        focused -> true.also { focused = false }
        else -> false
    }

    /** What [gameDisplay] is before a game opens the surface. */
    private companion object {
        /** No display has this id. */
        const val NO_DISPLAY = -1
    }
}
