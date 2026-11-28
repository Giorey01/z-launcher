package dev.zlauncher.input

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.QUICK_BRIGHTNESS
import dev.zlauncher.nav.QUICK_FIRST_ENTRY
import dev.zlauncher.nav.QUICK_VOLUME
import dev.zlauncher.nav.QuickDir

/** The keys that confirm in the quick panel. */
private val CONFIRM = setOf(KeyEvent.KEYCODE_BUTTON_A, KeyEvent.KEYCODE_DPAD_CENTER, KeyEvent.KEYCODE_ENTER)

/** The direction a key code stands for, `null` for any other key. */
private fun directionOf(code: Int): QuickDir? = when (code) {
    KeyEvent.KEYCODE_DPAD_UP -> QuickDir.UP
    KeyEvent.KEYCODE_DPAD_DOWN -> QuickDir.DOWN
    KeyEvent.KEYCODE_DPAD_LEFT -> QuickDir.LEFT
    KeyEvent.KEYCODE_DPAD_RIGHT -> QuickDir.RIGHT
    else -> null
}

/** The keys of the open quick panel: D-pad moves (or adjusts a slider), A runs, X dismisses a notification. */
object QuickPanelKeys {
    /** Handles [event] for the panel; `true` when it is one of its keys (B and R1 are the shortcuts' and pass). */
    fun handle(app: AppViewModel, event: KeyEvent): Boolean {
        val code = event.keyCode
        val dir = directionOf(code)
        val action = code in CONFIRM || code == KeyEvent.KEYCODE_BUTTON_X
        val mine = dir != null || action
        if (mine && event.action == KeyEvent.ACTION_DOWN) {
            if (dir != null) onDirection(app, dir) else if (event.repeatCount == 0) onAction(app, code)
        }
        return mine
    }

    /** A direction: Left and Right adjust a slider, the others move the focus. */
    private fun onDirection(app: AppViewModel, dir: QuickDir) {
        val panel = app.quickPanel
        val slider = panel.index == QUICK_BRIGHTNESS || panel.index == QUICK_VOLUME
        if (slider && (dir == QuickDir.LEFT || dir == QuickDir.RIGHT)) {
            panel.controls?.step(panel.index, if (dir == QuickDir.LEFT) -1 else 1)
        } else if (panel.move(dir)) {
            app.play(SoundAction.NAVIGATE)
        }
    }

    /** A or X on the focused item. */
    private fun onAction(app: AppViewModel, code: Int) {
        val panel = app.quickPanel
        val controls = panel.controls ?: return
        if (code == KeyEvent.KEYCODE_BUTTON_X) {
            if (panel.index >= QUICK_FIRST_ENTRY) controls.dismiss(panel.index)
        } else {
            app.play(SoundAction.SELECT)
            controls.activate(panel.index)
        }
    }
}
