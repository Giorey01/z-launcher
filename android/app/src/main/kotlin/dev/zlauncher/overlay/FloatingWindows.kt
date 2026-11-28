package dev.zlauncher.overlay

import android.content.Context
import android.graphics.PixelFormat
import android.hardware.display.DisplayManager
import android.os.Build
import android.view.Gravity
import android.view.View
import android.view.WindowManager
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.pad.ProvidePlay
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZLauncherTheme

/** Side of the bubble. */
private val BUBBLE_SIZE = 48.dp

/** Where the bubble starts, from the top of the display. */
private val BUBBLE_TOP = 96.dp

/** Distance of the sheet from the edges of the display. */
private val SHEET_MARGIN = 12.dp

/** Share of the display's height the sheet may take. */
private const val SHEET_HEIGHT_SHARE = 0.8f

/** Opacity of the bubble: it sits over a game and must not hide it. */
private const val BUBBLE_ALPHA = 0.85f

/**
 * The windows of the floating surface on the display [displayId]: a small bubble on the edge and, when it is tapped,
 * a sheet over the game. Both are `TYPE_APPLICATION_OVERLAY` windows that never take the input focus, so the pad stays
 * with the game, and need the "display over other apps" permission, which the caller checked. They are not a service:
 * they live as long as the launcher's process and are taken down with [dispose].
 */
class FloatingWindows(private val app: AppViewModel, private val content: OverlayContent, displayId: Int) {
    /** A context that belongs to the display of the game, so the windows open there. */
    private val context: Context = windowContext(app.zl, displayId)

    /** The window manager of that display. */
    private val windows = context.getSystemService(WindowManager::class.java)

    /** Lifecycle for the Compose views. */
    private val owner = WindowViewOwner().also { it.start() }

    /** The bubble's view, `null` once taken down. */
    private var bubble: View? = null

    /** The sheet's view, `null` while it is closed. */
    private var sheet: View? = null

    /** Shows the bubble on the edge of the display. */
    fun showBubble() {
        val params = overlayParams(WindowManager.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.END)
        params.y = (BUBBLE_TOP.value * context.resources.displayMetrics.density).toInt()
        val view = composeView { Bubble(onTap = ::showSheet) { dy -> moveBubble(params, dy) } }
        windows.addView(view, params)
        bubble = view
    }

    /** Opens the sheet over the game; the bubble steps aside. */
    fun showSheet() {
        if (sheet != null) return
        val metrics = context.resources.displayMetrics
        val maxHeight = (metrics.heightPixels * SHEET_HEIGHT_SHARE / metrics.density).dp
        val params = overlayParams(WindowManager.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM or Gravity.END)
        val margin = (SHEET_MARGIN.value * metrics.density).toInt()
        params.x = margin
        params.y = margin
        val view = composeView { OverlaySheet(app, content, maxHeight, onClose = ::hideSheet) }
        windows.addView(view, params)
        sheet = view
        bubble?.visibility = View.GONE
    }

    /** Closes the sheet and brings the bubble back; `false` when the sheet was not open. */
    fun hideSheet(): Boolean {
        val view = sheet ?: return false
        windows.removeView(view)
        sheet = null
        bubble?.visibility = View.VISIBLE
        return true
    }

    /** Takes both windows down and ends the views. */
    fun dispose() {
        sheet?.let(windows::removeView)
        bubble?.let(windows::removeView)
        sheet = null
        bubble = null
        owner.stop()
    }

    /** A Compose view in the launcher's theme with the sounds, ready to be added as a window. */
    private fun composeView(body: @Composable () -> Unit): ComposeView = ComposeView(context).also { view ->
        owner.attachTo(view)
        view.setContent {
            val theme by app.theme.collectAsState()
            theme?.let { ZLauncherTheme(it) { ProvidePlay(app::play, body) } }
        }
    }

    /** Moves the bubble down the edge by [dy] pixels, never above the top of the display. */
    private fun moveBubble(params: WindowManager.LayoutParams, dy: Int) {
        params.y = (params.y + dy).coerceAtLeast(0)
        bubble?.let { windows.updateViewLayout(it, params) }
    }

    /** Parameters of a window over the game that does not take the focus and leaves touches outside it to the game. */
    private fun overlayParams(width: Int, gravity: Int) = WindowManager.LayoutParams(
        width,
        WindowManager.LayoutParams.WRAP_CONTENT,
        WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
        PixelFormat.TRANSLUCENT,
    ).also { it.gravity = gravity }
}

/** The bubble: a round button in the accent colour that opens the sheet and can be dragged along the edge. */
@Composable
private fun Bubble(onTap: () -> Unit, onDrag: (dy: Int) -> Unit) {
    val theme = LocalZTheme.current
    Box(
        Modifier.size(BUBBLE_SIZE)
            .background(theme.accentStart.copy(alpha = BUBBLE_ALPHA), CircleShape)
            .pointerInput(Unit) { detectDragGestures { change, drag -> change.consume(); onDrag(drag.y.toInt()) } }
            .clickable(onClickLabel = stringResource(R.string.overlay_open_sheet), onClick = onTap),
        contentAlignment = Alignment.Center,
    ) {
        Icon(Icons.Rounded.Layers, contentDescription = stringResource(R.string.overlay_tile_label), tint = theme.textPrimary)
    }
}

/** A context whose windows open on the display [displayId] (the default display when it is gone). */
private fun windowContext(base: Context, displayId: Int): Context {
    val manager = base.getSystemService(DisplayManager::class.java)
    val display = manager.getDisplay(displayId) ?: manager.getDisplay(android.view.Display.DEFAULT_DISPLAY)
    val onDisplay = base.createDisplayContext(display)
    return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        onDisplay.createWindowContext(WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, null)
    } else {
        onDisplay
    }
}
