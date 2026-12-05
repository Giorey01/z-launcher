package dev.zlauncher.ui

import dev.zlauncher.ui.pad.motion
import dev.zlauncher.ui.pad.BLUR_IN_MS
import androidx.compose.runtime.getValue
import androidx.compose.animation.core.animateDpAsState
import androidx.activity.compose.BackHandler
import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.ui.draw.blur
import androidx.compose.ui.focus.focusProperties
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.zlauncher.display.Role
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Boot
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.isAppFolder
import dev.zlauncher.nav.UiMessage
import dev.zlauncher.overlay.OverlayDashboard
import dev.zlauncher.ui.drawer.DrawerScreen
import dev.zlauncher.ui.hero.HeroRoot
import dev.zlauncher.ui.home.HomeScreen
import dev.zlauncher.ui.home.LocalGridSpec
import dev.zlauncher.ui.home.dualGridSpec
import dev.zlauncher.ui.home.PlatformScreen
import dev.zlauncher.ui.home.FolderNameScreen
import dev.zlauncher.ui.menus.AppMenu
import dev.zlauncher.ui.menus.FolderTileMenu
import dev.zlauncher.ui.menus.SelectionMenu
import dev.zlauncher.ui.menus.SortMenu
import dev.zlauncher.ui.menus.GameMenu
import dev.zlauncher.ui.nowplaying.NowPlayingScreen
import dev.zlauncher.ui.menus.StartMenu
import dev.zlauncher.nav.Overlay
import dev.zlauncher.ui.onboarding.OnboardingScreen
import dev.zlauncher.ui.pad.ProvidePlay
import dev.zlauncher.ui.info.GameInfoScreen
import dev.zlauncher.ui.picker.ConsolePickerScreen
import dev.zlauncher.ui.pods.PodScreen
import dev.zlauncher.ui.picker.EmulatorPickerScreen
import dev.zlauncher.ui.settings.SettingsAside
import dev.zlauncher.ui.settings.SettingsMain
import dev.zlauncher.ui.settings.ScreenScraperDialog
import dev.zlauncher.ui.settings.BackupDialogs
import dev.zlauncher.ui.pcgames.ContainerIdDialog
import dev.zlauncher.ui.settings.SgdbKeyDialog
import dev.zlauncher.ui.settings.EmulatorUpdateDialog
import dev.zlauncher.ui.settings.SteamAccountDialog
import dev.zlauncher.ui.single.SingleRoot
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.WallpaperScreen
import kotlinx.coroutines.delay

/** How long a message stays on screen, in milliseconds. */
private const val MESSAGE_MS = 6000L

/**
 * The whole UI of one window: BACK pops a screen (on the Home it does nothing, so the launcher is never left by
 * mistake) and the part drawn depends on the [role] of the display: the grid, the hero area or both. While a
 * game runs on another display, this one ([displayId]) shows the now playing screen instead.
 */
@Composable
fun ScreenRoot(app: AppViewModel, role: Role, displayId: Int) {
    BackHandler(enabled = true) { app.back() }
    val playing = app.nowPlaying?.takeIf { it.displayId != displayId }
    ProvidePlay(app::play) {
        Surface(Modifier.fillMaxSize(), color = LocalZTheme.current.backgroundEnd, contentColor = LocalZTheme.current.textPrimary) {
            if (app.overlays.dashboardOn(displayId)) {
                OverlayDashboard(app)
                return@Surface
            }
            if (playing != null) {
                NowPlayingScreen(app, playing)
                return@Surface
            }
            when (role) {
                Role.GRID -> GridRoot(app)
                Role.HERO -> HeroRoot(app)
                Role.SINGLE -> SingleRoot(app)
            }
            // Drawn after the screens, in this window, so the pad reaches it and B closes only it.
            if (app.settings.wantSgdbKey && role != Role.HERO) {
                SgdbKeyDialog(app) { app.settings.wantSgdbKey = false }
            }
            if (app.settings.wantSteamAccount && role != Role.HERO) {
                SteamAccountDialog(app) { app.settings.wantSteamAccount = false }
            }
            app.settings.updates.selected?.takeIf { role != Role.HERO }?.let { EmulatorUpdateDialog(app.settings.updates, it) }
            if (role != Role.HERO) BackupDialogs(app.settings.backup)
            PcContainerEditor(app, role)
            if (app.settings.wantScreenScraper && role != Role.HERO) {
                ScreenScraperDialog(app) { app.settings.wantScreenScraper = false }
            }
        }
    }
}

/** The editor of the container number of a PC client (Settings, PC games), while one is being typed. */
@Composable
private fun PcContainerEditor(app: AppViewModel, role: Role) {
    val client = app.settings.pcContainerFor?.takeIf { role != Role.HERO } ?: return
    ContainerIdDialog(
        client.name,
        client.container,
        { id ->
            app.settings.pcContainerFor = null
            app.settings.change { it.setPcContainer(client.id, id) }
        },
        { app.settings.pcContainerFor = null },
    )
}

/**
 * The grid display: main wallpaper, the setup or the Home with its screens and menus, and the message line. Its
 * columns are the ones of the zoom level (RF-23).
 */
@Composable
fun GridRoot(app: AppViewModel) {
    val level = LocalZTheme.current.settings.gridZoomLevel.toInt()
    val spec = remember(level) { dualGridSpec(level) }
    CompositionLocalProvider(LocalGridSpec provides spec) {
        WallpaperScreen(LocalZTheme.current.wallpaperMain) {
            GridContent(app, single = false)
            app.message?.let { MessageLine(it, { app.message = null }, Modifier.align(Alignment.BottomCenter)) }
        }
    }
}

/** How much the screen behind a menu blurs. */
private val MENU_BLUR = 10.dp

/** The setup or the Home with its screens; [single] is true when this display also shows the settings list. */
@Composable
fun GridContent(app: AppViewModel, single: Boolean) {
    val menuOpen = app.overlay != null
    // The quick panel of the dual-screen mode is on the other display: this one is not blurred behind it.
    val blurred = menuOpen && (single || app.overlay != Overlay.StatusPanel)
    // The screen behind a menu blurs in a moment instead of in one frame.
    val blur by animateDpAsState(if (blurred) MENU_BLUR else 0.dp, motion(BLUR_IN_MS), label = "menuBlur")
    Box(
        Modifier.fillMaxSize()
            .focusProperties { canFocus = !menuOpen }
            .then(if (blur > 0.dp && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Modifier.blur(blur) else Modifier),
    ) {
        when (app.boot) {
            Boot.Loading -> Unit
            Boot.Onboarding -> OnboardingScreen(app)
            Boot.Ready -> ReadyScreens(app, single)
        }
    }
    if (!single) OpenOverlay(app)
}

/** The menu or panel that is open over the screens, if any. */
@Composable
internal fun OpenOverlay(app: AppViewModel) {
    when (val menu = app.overlay) {
        null -> Unit
        is Overlay.GameMenu -> GameMenu(app, menu)
        Overlay.StartMenu -> StartMenu(app)
        // The quick panel is drawn by the hero area (or the single-screen root), where the pill is.
        Overlay.StatusPanel -> Unit
        is Overlay.AppMenu -> AppMenu(app, menu)
        Overlay.SortMenu -> SortMenu(app)
        Overlay.SelectionMenu -> SelectionMenu(app)
        is Overlay.FolderMenu -> FolderTileMenu(app, menu)
        Overlay.SocialPanel -> dev.zlauncher.ui.social.SocialPanel(app)
    }
}

/** The Home or the screen on top of it, then the open menu. */
@Composable
private fun ReadyScreens(app: AppViewModel, single: Boolean) {
    when (val screen = app.top) {
        null -> HomeScreen(app)
        is Screen.Platform -> if (screen.isAppFolder()) DrawerScreen(app, screen) else PlatformScreen(app, screen)
        is Screen.FolderName -> FolderNameScreen(app, screen)
        Screen.Drawer -> DrawerScreen(app, null)
        Screen.Picker -> EmulatorPickerScreen(app)
        is Screen.ConsolePicker, is Screen.PcBrowse -> PickerScreen(app, screen)
        is Screen.GameInfo, is Screen.EditGame, is Screen.EditGameText -> GameScreens(app, screen)
        is Screen.Pod -> PodScreen(app, screen)
        Screen.PodManagement -> dev.zlauncher.ui.pods.PodManagementScreen(app, single)
        Screen.Search -> dev.zlauncher.ui.search.SearchScreen(app)
        Screen.Settings -> if (single) SettingsMain(app) else SettingsAside(app)
    }
}

/** The screens that pick something: the console of an app, or what a PC game or a PC client's folder is. */
@Composable
private fun PickerScreen(app: AppViewModel, screen: Screen) {
    when (screen) {
        is Screen.ConsolePicker -> ConsolePickerScreen(app, screen)
        is Screen.PcBrowse -> dev.zlauncher.ui.pcgames.PcBrowseScreen(app, screen)
        else -> Unit
    }
}

/** The screens of one game: its Info tabs and the editing of its data. */
@Composable
private fun GameScreens(app: AppViewModel, screen: Screen) {
    when (screen) {
        is Screen.GameInfo -> GameInfoScreen(app, screen)
        is Screen.EditGame -> dev.zlauncher.ui.edit.EditGameScreen(app, screen)
        is Screen.EditGameText -> dev.zlauncher.ui.edit.EditTextScreen(app, screen)
        else -> Unit
    }
}

/** A translated message at the bottom, gone after a few seconds. It never takes the focus. */
@Composable
internal fun MessageLine(message: UiMessage, onGone: () -> Unit, modifier: Modifier) {
    LaunchedEffect(message) {
        delay(MESSAGE_MS)
        onGone()
    }
    val theme = LocalZTheme.current
    Box(modifier.navigationBarsPadding().padding(16.dp).fillMaxWidth().background(theme.cardEnd, RoundedCornerShape(12.dp)).padding(16.dp)) {
        Text(message.text(), color = theme.textPrimary)
    }
}
