package dev.zlauncher.input

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Boot
import dev.zlauncher.nav.Overlay
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.isAppFolder

/**
 * The launcher's gamepad shortcuts, for the buttons the focus system does not use (RF-36): B back, Start the Start
 * menu (its Settings entry opens the settings), X on the Home swaps the two screens, elsewhere X searches the drawer
 * or sorts a folder; LB and RB step platforms, tabs of a sheet or of the Pod screen, and on the Home and in the drawer
 * RB opens the quick panel and LB the social panel. Select does nothing here: it is kept for the in-game overlay
 * shortcut (Select + R3). L2 and R2 are left to the grids, which jump a page with them.
 */
class GamepadShortcuts(private val app: AppViewModel) {
    /** Handles the launcher shortcut of [keyCode]; `false` when it is not one. */
    fun handle(keyCode: Int): Boolean = when (keyCode) {
        KeyEvent.KEYCODE_BUTTON_B -> true.also { goBack() }
        KeyEvent.KEYCODE_BUTTON_START -> if (app.boot == Boot.Ready) true.also { toggleStartMenu() } else false
        KeyEvent.KEYCODE_BUTTON_L1 -> handleBumper(-1)
        KeyEvent.KEYCODE_BUTTON_R1 -> handleBumper(1)
        KeyEvent.KEYCODE_BUTTON_X -> handleX()
        else -> false
    }

    /** Whether the Home is on screen with nothing open over it and nothing grabbed. */
    private fun bareHome(): Boolean =
        app.boot == Boot.Ready && app.top == null && app.overlay == null && !app.drawerSearching && app.organize.grabbed == null

    /** X swaps the screens on the Home, toggles search in the app drawer and opens the sort menu in a folder. */
    private fun handleX(): Boolean {
        val top = app.top
        return when {
            app.overlay == Overlay.StatusPanel -> false
            bareHome() -> app.swapScreens()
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

    /** Steps platforms when in a folder, tabs in the Pod screen and in a game's sheet; RB opens the status panel and LB the social one where they are free. */
    private fun handleBumper(delta: Int): Boolean = when {
        handlePanels(delta) -> true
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

    /** RB opens or closes the quick panel and LB the social one; `false` when the bumper is not for a panel here. */
    private fun handlePanels(delta: Int): Boolean = when {
        app.overlay == Overlay.StatusPanel -> true.also { if (delta > 0) closeStatusPanel() }
        app.overlay == Overlay.SocialPanel -> true.also { if (delta < 0) closeSocialPanel() }
        !canOpenStatusPanel() -> false
        delta > 0 -> true.also { openStatusPanel() }
        else -> true.also { openSocialPanel() }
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

    /** Opens the social panel (RF-69). */
    private fun openSocialPanel() {
        app.overlay = Overlay.SocialPanel
        app.play(SoundAction.DISCORD_OPEN)
    }

    /** LB (L1) again closes the social panel. */
    private fun closeSocialPanel() {
        app.overlay = null
        app.play(SoundAction.DISCORD_CLOSE)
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

    /** Start opens the Start menu on the Home and closes it when it is open. */
    private fun toggleStartMenu() {
        if (app.top != null || app.overlay == Overlay.StatusPanel || app.overlay == Overlay.SocialPanel) return
        app.overlay = if (app.overlay == Overlay.StartMenu) null else Overlay.StartMenu.also { app.play(SoundAction.OPEN_EDIT) }
    }
}
