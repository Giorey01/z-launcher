package dev.zlauncher.overlay

import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.pods.OverlaySession

/**
 * The single-screen surface (`docs/spec/overlay.md` §3): a small bubble on the edge of the game's display; a tap opens a
 * sheet over the game with the compact views and the expanded view of the one the user picked, closing it brings the
 * bubble back. It is only drawn once the user has given "display over other apps"; without it [open] does nothing.
 */
class FloatingSurface(private val app: AppViewModel, private val content: OverlayContent) : OverlaySurface {
    override val kind: SurfaceKind = SurfaceKind.FLOATING

    /** The windows of the game in progress, `null` when there are none. */
    private var windows: FloatingWindows? = null

    override fun open(session: OverlaySession) {
        close()
        if (!OverlayPermission.granted(app.zl)) return
        windows = FloatingWindows(app, content, session.displayId).also { it.showBubble() }
    }

    override fun close() {
        windows?.dispose()
        windows = null
    }

    override fun reveal() {
        windows?.showSheet()
    }

    override fun back(): Boolean = windows?.hideSheet() ?: false
}
