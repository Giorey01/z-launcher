package dev.zlauncher.overlay.trigger

import android.accessibilityservice.AccessibilityService
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.KeyEvent
import android.view.accessibility.AccessibilityEvent
import androidx.lifecycle.ViewModelProvider
import dev.zlauncher.ZLauncherApp
import dev.zlauncher.core.nativecore.overlayCombo
import dev.zlauncher.core.nativecore.overlayComboHoldMs
import dev.zlauncher.input.REMAP_KEYS
import dev.zlauncher.nav.AppViewModel

/**
 * The optional pad shortcut for the overlays during a game (RF-88): an accessibility service the user turns on in the
 * system settings. It only looks at the keys, never consumes one and reads nothing on the screen; holding the buttons
 * of the core's combination (Select and R3) while a game with overlays is in front opens them, as the Quick Settings
 * tile does.
 */
class OverlayKeyService : AccessibilityService() {
    /** The launcher's state, shared with its windows. */
    private val app: AppViewModel by lazy {
        val application = application as ZLauncherApp
        ViewModelProvider(application, ViewModelProvider.AndroidViewModelFactory(application))[AppViewModel::class.java]
    }

    /** Tells when the combination has been held long enough. */
    private val combo by lazy { ComboDetector(overlayCombo().mapNotNull { REMAP_KEYS[it] }.toSet(), overlayComboHoldMs().toLong()) }

    /** Checks the hold while the keys stay down (a held key sends no new event). */
    private val handler = Handler(Looper.getMainLooper())

    /** Fires the shortcut if the keys are still held. */
    private val check = Runnable { if (combo.poll(SystemClock.uptimeMillis())) open() }

    /** Every key of the device passes here first; it is always handed on to the game. */
    override fun onKeyEvent(event: KeyEvent): Boolean {
        val down = event.action == KeyEvent.ACTION_DOWN
        if (event.repeatCount > 0) return false
        if (combo.onKey(event.keyCode, down, event.eventTime)) open()
        handler.removeCallbacks(check)
        if (down) handler.postDelayed(check, overlayComboHoldMs().toLong())
        return false
    }

    /** Opens the overlays when a game with overlays is in front. */
    private fun open() {
        if (app.overlays.hasSurface) app.overlays.reveal()
    }

    /** Nothing on the screen is read. */
    override fun onAccessibilityEvent(event: AccessibilityEvent?) = Unit

    /** Nothing to stop. */
    override fun onInterrupt() = Unit
}
