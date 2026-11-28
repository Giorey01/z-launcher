package dev.zlauncher.input

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Boot
import dev.zlauncher.nav.Overlay
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.isAppFolder

/**
 * The launcher's gamepad shortcuts, for the buttons the focus system does not use: B back, Start the settings
 * (RF-36), Select the Start menu, X search or sort, LB and RB step platforms, tabs of a sheet or of the Pod screen.
 */
class GamepadShortcuts(private val app: AppViewModel) {
    /** Handles the launcher shortcut of [keyCode]; `false` when it is not one. */
    fun handle(keyCode: Int): Boolean = when (keyCode) {
        KeyEvent.KEYCODE_BUTTON_B -> true.also { goBack() }
        KeyEvent.KEYCODE_BUTTON_START -> openSettings()
        KeyEvent.KEYCODE_BUTTON_SELECT -> if (app.boot == Boot.Ready) true.also { toggleStartMenu() } else false
        KeyEvent.KEYCODE_BUTTON_L1 -> handleBumper(-1)
        KeyEvent.KEYCODE_BUTTON_R1 -> handleBumper(1)
        KeyEvent.KEYCODE_BUTTON_X -> handleX()
        else -> false
    }

    /** X toggles search when inside the app drawer. */
    private fun handleX(): Boolean {
        val top = app.top
        return when {
            app.overlay == Overlay.StatusPanel -> false
            top is Screen.Drawer || top?.isAppFolder() == true -> {
                app.drawerSearching = !app.drawerSearching
                app.play(SoundAction.OPEN_EDIT)
                true
            }
            top is Screen.Platform && app.overlay == null && app.organize.grabbed == null -> {
                app.overlay = Overlay.SortMenu
                app.play(SoundAction.OPEN_EDIT)
                true
            }
            else -> false
        }
    }

    /** Steps platforms when in a folder, tabs in the Pod screen and in a game's sheet; RB opens the status panel where it is free. */
    private fun handleBumper(delta: Int): Boolean = when {
        app.overlay == Overlay.StatusPanel -> {
            if (delta > 0) closeStatusPanel()
            true
        }
        delta > 0 && canOpenStatusPanel() -> true.also { openStatusPanel() }
        app.top is Screen.Platform && app.overlay == null -> {
            app.stepPlatform(delta)
            true
        }
        app.top is Screen.GameInfo -> {
            if (app.infoTabs.step(delta)) app.play(SoundAction.NAVIGATE)
            true
        }
        app.top == Screen.PodManagement -> {
            app.podManager.stepTab(delta)
            app.play(SoundAction.NAVIGATE)
            true
        }
        else -> false
    }

    /** Whether RB may open the status panel: on the Home and in the app drawer, with nothing else open or grabbed. */
    private fun canOpenStatusPanel(): Boolean =
        app.boot == Boot.Ready && app.overlay == null && !app.drawerSearching && app.organize.grabbed == null &&
            (app.top == null || app.top == Screen.Drawer)

    /** Opens the status panel (RF-68). */
    private fun openStatusPanel() {
        app.quickPanel.reset()
        app.overlay = Overlay.StatusPanel
        app.play(SoundAction.OPEN_EDIT)
    }

    /** RB (R1) again closes the quick panel. */
    private fun closeStatusPanel() {
        app.overlay = null
        app.play(SoundAction.BACK)
    }

    /** B: close the menu or leave the screen (never the Home). */
    private fun goBack() {
        if (app.back()) app.play(SoundAction.BACK)
    }

    /** Start opens the settings from wherever the launcher is, once it is ready (RF-36); not while an item is grabbed. */
    private fun openSettings(): Boolean {
        if (app.boot != Boot.Ready || app.organize.grabbed != null || app.top == Screen.Settings) return false
        app.play(SoundAction.OPEN_EDIT)
        app.open(Screen.Settings)
        return true
    }

    /** Select opens the Start menu on the Home and closes it when it is open. */
    private fun toggleStartMenu() {
        if (app.top != null || app.overlay == Overlay.StatusPanel) return
        app.overlay = if (app.overlay == Overlay.StartMenu) null else Overlay.StartMenu.also { app.play(SoundAction.OPEN_EDIT) }
    }
}
