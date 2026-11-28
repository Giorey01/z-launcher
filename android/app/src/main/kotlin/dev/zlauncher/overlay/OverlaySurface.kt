package dev.zlauncher.overlay

import dev.zlauncher.pods.OverlayItem
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.OverlaySession

/** An overlay that is on for the game in progress: the declaration of its Pod and the name to show. */
data class ActiveOverlay(
    /** The declaration, with its key, its Pod and the two views. */
    val item: OverlayItem,
    /** The label in the app's language. */
    val label: String,
) {
    /** The key the settings know the overlay by. */
    val key: String get() = item.key
}

/** What a surface draws: the game, the overlays that are on and the host each Pod draws with. */
interface OverlayContent {
    /** The game in progress, `null` when there is none. */
    val session: OverlaySession?

    /** The overlays that are on, in the user's order. */
    val overlays: List<ActiveOverlay>

    /** The host of the Pod [podId] for its overlays; `null` when the Pod has none in this game. */
    fun hostFor(podId: String): PodHost?
}

/**
 * A place where the host draws the overlays of a game (`docs/spec/overlay.md` §3). A surface knows nothing of the Pods:
 * it takes what [OverlayContent] gives it and decides the space, the input and the way to open and close.
 */
interface OverlaySurface {
    /** Which surface this is. */
    val kind: SurfaceKind

    /** A game started: show the overlays of [session]. */
    fun open(session: OverlaySession)

    /** The game is over: take everything down. */
    fun close()

    /** The user asked to see the overlays (the Quick Settings tile): open the sheet, or give the dashboard the focus. */
    fun reveal()

    /** Back (B): `true` when the surface closed or stepped out of something, `false` when it had nothing to go back from. */
    fun back(): Boolean
}
