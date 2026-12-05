package dev.zlauncher

import android.app.ActivityOptions
import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.os.Bundle
import android.view.Display
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.WindowManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import dev.zlauncher.core.nativecore.LaunchScreen
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.display.DisplayRoles
import dev.zlauncher.display.Role
import dev.zlauncher.display.RoleEntrance
import dev.zlauncher.input.ControllerTracker
import dev.zlauncher.input.GamepadShortcuts
import dev.zlauncher.input.QuickPanelKeys
import dev.zlauncher.input.StickInput
import dev.zlauncher.input.resolveGlyphStyle
import dev.zlauncher.input.withStyle
import dev.zlauncher.launch.LaunchExecutor
import dev.zlauncher.launch.LaunchFailure
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Boot
import dev.zlauncher.nav.NowPlaying
import dev.zlauncher.nav.Overlay
import dev.zlauncher.nav.OrganizeKeys
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.UiEvent
import dev.zlauncher.nav.isAppFolder
import dev.zlauncher.ui.ScreenRoot
import dev.zlauncher.ui.glyphs.GlyphStyle
import dev.zlauncher.ui.glyphs.LocalGlyphStyle
import dev.zlauncher.ui.settings.SettingsKeys
import dev.zlauncher.ui.theme.ZLauncherTheme
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import java.lang.ref.WeakReference

/**
 * One window of the launcher. Which part of the UI it shows depends on the display it is on (see
 * [DisplayRoles]): the grid, the hero area, or both. All windows share one [AppViewModel], so what is focused
 * on one display shows on the other. Gamepad input is handled by the window that shows the grid: the other
 * window forwards its keys there.
 */
abstract class ScreenActivity : ComponentActivity() {
    /** The launcher's state, shared by every window. */
    protected val app: AppViewModel by lazy {
        ViewModelProvider(application as ZLauncherApp, ViewModelProvider.AndroidViewModelFactory(application))[AppViewModel::class.java]
    }

    /** Moves the focus with the left stick (sends D-pad key events to this window). */
    private val stick = StickInput { dispatchKeyEvent(it) }

    /** What the buttons the focus system does not use do. */
    private val shortcuts by lazy { GamepadShortcuts(app) }

    /** What this window shows now. */
    var role by mutableStateOf(Role.SINGLE)
        private set

    /** Grows whenever a display is added, removed or changed, so the role is worked out again. */
    private var displaysTick by mutableIntStateOf(0)

    /** Reacts to displays coming and going (an HDMI screen, the second screen switching on). */
    private val displayListener = object : DisplayManager.DisplayListener {
        /** A display appeared. */
        override fun onDisplayAdded(displayId: Int) = bump()

        /** A display went away. */
        override fun onDisplayRemoved(displayId: Int) = bump()

        /** A display changed state or size. */
        override fun onDisplayChanged(displayId: Int) = bump()

        /** Re-evaluates the roles. */
        private fun bump() {
            displaysTick++
        }
    }

    /** Builds the content: the themed root that picks the part for this window's role. */
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        getSystemService(DisplayManager::class.java).registerDisplayListener(displayListener, null)
        ControllerTracker.scan()
        hideSystemBars()
        setContent {
            val theme by app.theme.collectAsState()
            val settings = theme?.settings
            val context = LocalContext.current
            val displayId = display?.displayId ?: 0
            val upper = remember(settings?.externalDisplayDocking, displaysTick) {
                val dm = context.getSystemService(DisplayManager::class.java)
                settings != null && DisplayRoles.isLarger(DisplayRoles.candidates(dm, settings.externalDisplayDocking), displayId)
            }
            val computed = remember(settings, displaysTick) {
                if (settings == null) {
                    Role.SINGLE
                } else {
                    val dm = context.getSystemService(DisplayManager::class.java)
                    val candidates = DisplayRoles.candidates(dm, settings.externalDisplayDocking)
                    DisplayRoles.resolve(settings, candidates, displayId)
                }
            }
            LaunchedEffect(computed) { onRoleChanged(computed) }
            theme?.let {
                CompositionLocalProvider(LocalGlyphStyle provides glyphStyle()) {
                    ZLauncherTheme(it) {
                        // X swaps the screens: the new content of this display slides in from the other one.
                        RoleEntrance(role, fromBelow = upper) { ScreenRoot(app, role, displayId) }
                        // The second screen beside the game, darkened as the settings say (the touches go through).
                        val veil = 1f - it.settings.secondaryBrightness
                        if (displayId != Display.DEFAULT_DISPLAY && veil > 0f) {
                            Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = veil)))
                        }
                    }
                }
            }
        }
        lifecycleScope.launch { repeatOnLifecycle(Lifecycle.State.STARTED) { followEvents() } }
        lifecycleScope.launch {
            snapshotFlow { withoutFocus() }.collect(::applyFocusable)
        }
    }

    /** Draws edge to edge and hides the system bars: the launcher uses the whole display. */
    private fun hideSystemBars() {
        WindowCompat.setDecorFitsSystemWindows(window, false)
        WindowInsetsControllerCompat(window, window.decorView).apply {
            hide(WindowInsetsCompat.Type.systemBars())
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
    }

    /** Stores a new role; a window that shows the grid becomes the one that takes the input. */
    private fun onRoleChanged(next: Role) {
        role = next
        if (next != Role.HERO) inputHost = WeakReference(this)
        onRoleApplied(next)
    }

    /** Hook for the subclasses: the role of this window is now [role]. */
    protected open fun onRoleApplied(role: Role) = Unit

    /** Carries out the launch requests of the view model, while this window is the one that shows the grid. */
    private suspend fun followEvents() {
        snapshotFlowOfRole().collectLatest { r -> if (r != Role.HERO) app.events.collect(::carryOut) }
    }

    /** The role as a flow. */
    private fun snapshotFlowOfRole() = androidx.compose.runtime.snapshotFlow { role }

    /** Starts what the view model asked for and reports a failure. */
    private fun carryOut(event: UiEvent) {
        val failure: LaunchFailure? = when (event) {
            is UiEvent.StartGame -> startGame(event)
            is UiEvent.StartApp -> LaunchExecutor.launchApp(this, event.packageName)
        }
        failure?.let(app::report)
    }

    /**
     * Starts a game on the display the user picked, or on the one the settings choose; when that is another
     * display, this one shows the game as now playing.
     */
    private fun startGame(event: UiEvent.StartGame): LaunchFailure? {
        val target = event.displayId ?: launchDisplay(event.screen)
        val failure = LaunchExecutor.launch(this, event.intent, target)
        if (failure == null && event.game != null) app.onGameStarted(event.game, event.intent.`package`, target ?: currentDisplayId())
        val elsewhere = target?.takeIf { it != currentDisplayId() }
        if (failure == null && event.game != null && elsewhere != null) app.startNowPlaying(event.game, elsewhere)
        return failure
    }

    /** The display for games: [screen] (the game's or its console's choice) or the setting's; `null` for this one. */
    private fun launchDisplay(screen: LaunchScreen?): Int? {
        val settings = app.theme.value?.settings ?: return null
        val candidates = DisplayRoles.candidates(getSystemService(DisplayManager::class.java), settings.externalDisplayDocking)
        return DisplayRoles.launchDisplay(screen?.let { settings.copy(launchScreen = it) } ?: settings, candidates)
    }

    /** The id of the display this window is on. */
    private fun currentDisplayId(): Int = display?.displayId ?: Display.DEFAULT_DISPLAY

    /**
     * While this window shows the now playing screen it must not take the input focus, or a touch here would
     * move the gamepad away from the game. The dimming is only drawn (a black layer): a window brightness
     * override was tried on the Thor and Android applied it to the game's display, not to this one.
     */
    private fun applyFocusable(unfocusable: Boolean) {
        if (unfocusable) {
            window.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE)
        }
    }

    /**
     * Whether this window stays out of the input focus: it shows the now playing screen of a game on another display,
     * or the overlay dashboard, until the dashboard is given the focus (`docs/spec/overlay.md` §4).
     */
    private fun withoutFocus(): Boolean {
        val playing: NowPlaying? = app.nowPlaying
        val behindGame = playing != null && playing.displayId != currentDisplayId()
        val dashboard = app.overlays.dashboardOn(currentDisplayId())
        return behindGame || (dashboard && !app.overlays.dashboardHasFocus(currentDisplayId()))
    }

    /** Back in the foreground (also after a game): screens put their focus back. */
    override fun onResume() {
        super.onResume()
        app.endNowPlaying(currentDisplayId())
        if (role != Role.HERO) inputHost = WeakReference(this)
        app.onResumed()
    }

    /** Stops listening to the displays. */
    override fun onDestroy() {
        getSystemService(DisplayManager::class.java).unregisterDisplayListener(displayListener)
        super.onDestroy()
    }

    /** Whether this window hands its input to [host]: it only shows the hero, and the overlay dashboard does not hold the pad. */
    private fun forwardsTo(host: ScreenActivity): Boolean =
        host !== this && role == Role.HERO && !app.overlays.dashboardHasFocus(currentDisplayId())

    /**
     * Sends the keys of a window that only shows the hero to the window that shows the grid. A button press the
     * remapping page waits for is taken there; every other key gets its controller's remapping (RF-38).
     */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val host = inputHost?.get()
        if (host != null && forwardsTo(host)) {
            return host.dispatchKeyEvent(event)
        }
        ControllerTracker.note(event.device)
        return app.remapper.captures(event) || dispatchStyled(app.remapper.map(event).withStyle(glyphStyle()))
    }

    /** Sends the stick's motion to the window that takes the input; the motion itself still goes on to the views. */
    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        val host = inputHost?.get()
        if (host != null && forwardsTo(host)) return host.dispatchGenericMotionEvent(ev)
        stick.onMotion(ev)
        return super.dispatchGenericMotionEvent(ev)
    }

    /** A window that goes to the background lets go of a held stick direction. */
    override fun onPause() {
        stick.reset()
        super.onPause()
    }

    /** The style of the hints now: the setting, or the controller used last on Automatic. */
    private fun glyphStyle(): GlyphStyle {
        val settings = app.theme.value?.settings ?: return GlyphStyle.Default
        return resolveGlyphStyle(settings.buttonGlyphs, ControllerTracker.family)
    }

    /** Offers a key (already mapped to the style) to the shortcuts, then to the views. */
    private fun dispatchStyled(event: KeyEvent): Boolean {
        val inSettings = app.top == Screen.Settings && !app.settings.editing
        val consumed = (app.overlay == Overlay.StatusPanel && QuickPanelKeys.handle(app, event)) ||
            (app.organize.grabbed != null && OrganizeKeys.handle(app, event)) ||
            (inSettings && event.action == KeyEvent.ACTION_DOWN && SettingsKeys.handle(app, event)) ||
            (inSettings && event.action == KeyEvent.ACTION_UP && SettingsKeys.consumes(event))
        return if (consumed) true else super.dispatchKeyEvent(event)
    }

    /** Gamepad buttons the focus system does not use: B is back, Start the settings, Select the Start menu. */
    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        if (event.repeatCount > 0) return super.onKeyDown(keyCode, event)
        val handled = shortcuts.handle(keyCode)
        return if (handled) true else super.onKeyDown(keyCode, event)
    }

    /** Starts the companion window on the other display when the dual-screen mode needs one. */
    protected fun startCompanion(context: Context, displayId: Int, target: Class<out ScreenActivity>) {
        val options = ActivityOptions.makeBasic().setLaunchDisplayId(displayId).toBundle()
        context.startActivity(Intent(context, target).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), options)
    }

    /** The window that handles the input (it shows the grid). */
    companion object {
        /** The window that shows the grid; the others forward their keys to it. */
        var inputHost: WeakReference<ScreenActivity>? = null
    }
}
