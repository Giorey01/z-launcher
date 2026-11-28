package dev.zlauncher.overlay

import android.hardware.display.DisplayManager
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.display.DisplayRoles
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.pods.AppPodHost
import dev.zlauncher.pods.OverlayItem
import dev.zlauncher.pods.OverlaySession
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.overlaySlots
import kotlinx.coroutines.launch

/**
 * The host of the overlays (`docs/spec/overlay.md` §3): knows which overlays are on and in what order (the user's
 * choices, [prefs]), picks the surface for the game that starts and tells it to open and close. It keeps one host per
 * Pod with an overlay for the length of the game and registers it for the launcher's events, so the Pods hear that a game
 * started and ended whether or not one of their screens is open.
 */
class OverlayHost(private val app: AppViewModel) : OverlayContent {
    /** The user's choices: the switch, the overlays on and their order. */
    val prefs = OverlayPrefs(app)

    /** The dashboard on the free display of a dual-screen handheld. */
    val secondScreen = SecondScreenSurface(this)

    /** The bubble and the sheet over the game. */
    private val floating = FloatingSurface(app, this)

    override var session by mutableStateOf<OverlaySession?>(null)
        private set

    override var overlays by mutableStateOf<List<ActiveOverlay>>(emptyList())
        private set

    /** The surface drawing the game in progress, `null` when none does. */
    private var surface: OverlaySurface? = null

    /** The hosts of the Pods with an overlay in the game in progress, by Pod id. */
    private val hosts = HashMap<String, AppPodHost>()

    init {
        prefs.reload()
    }

    override fun hostFor(podId: String): PodHost? = hosts[podId]

    /** Whether the dashboard is drawn on the display [displayId]: the game runs on the other one. */
    fun dashboardOn(displayId: Int): Boolean = secondScreen.shownOn(displayId)

    /** Whether the dashboard on [displayId] has the input focus, and so the pad (and not the game). */
    fun dashboardHasFocus(displayId: Int): Boolean = dashboardOn(displayId) && secondScreen.focused

    /** [game] started through [emulator] on the display [displayId]: the Pods hear it, and the overlays open. */
    fun onGameStarted(game: GameEntry, emulator: String?, displayId: Int) {
        app.viewModelScope.launch {
            try {
                start(OverlaySession(game, emulator, displayId, System.currentTimeMillis()))
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** The game is over (the session was counted, dropped, or the display is back): the overlays close. */
    fun onGameEnded() {
        if (session == null) return
        surface?.close()
        surface = null
        hosts.values.forEach(app.podHosts::removeStanding)
        hosts.clear()
        overlays = emptyList()
        session = null
    }

    /** Whether the game in progress has overlays on a surface. */
    val hasSurface: Boolean get() = surface != null

    /** The user asked to see the overlays (the Quick Settings tile). */
    fun reveal() {
        surface?.reveal()
    }

    /** Back (B) went to the overlays first: `true` when a surface used it. */
    fun back(): Boolean = surface?.back() ?: false

    /** Opens what the game needs: the active overlays, their hosts, the surface; then tells the Pods. */
    private suspend fun start(next: OverlaySession) {
        onGameEnded()
        val active = activeOverlays()
        val kind = chooseSurface(inputsFor(next, active.size))
        session = next
        overlays = active
        if (active.isNotEmpty()) openHosts(active)
        surface = surfaceOf(kind)?.also { it.open(next) }
        app.podHosts.announceGameStarted(next.game, next.emulator, next.displayId)
    }

    /** The overlays that are on, declared by an installed Pod, in the user's order. */
    private suspend fun activeOverlays(): List<ActiveOverlay> {
        prefs.load()
        val declared = app.zl.pods.overlaySlots().associateBy { it.key }
        val labels = prefs.entries.associate { it.key to it.label }
        if (!prefs.enabled) return emptyList()
        return prefs.entries.filter { it.on }.mapNotNull { setting ->
            declared[setting.key]?.let { ActiveOverlay(it, labels[setting.key] ?: setting.key) }
        }
    }

    /** What decides the surface for [next] with [count] overlays on. */
    private suspend fun inputsFor(next: OverlaySession, count: Int): SurfaceInputs {
        val settings = app.theme.value?.settings
        val manager = app.zl.getSystemService(DisplayManager::class.java)
        val candidates = settings?.let { DisplayRoles.candidates(manager, it.externalDisplayDocking) }.orEmpty()
        val both = app.zl.core.call { it.platformUsesBothScreens(next.game.platformId) }
        return SurfaceInputs(
            enabled = count > 0,
            activeOverlays = count,
            dualScreen = settings != null && DisplayRoles.isDual(settings, candidates),
            usesBothScreens = both,
            canDrawOver = OverlayPermission.granted(app.zl),
        )
    }

    /** One host per Pod of [active], listening to the launcher's events until the game ends. */
    private fun openHosts(active: List<ActiveOverlay>) {
        val theme = app.theme.value ?: return
        for (item in active.map { it.item }.distinctBy(OverlayItem::podId)) {
            val entry = app.zl.pods.findEntry(item.podId) ?: continue
            val host = AppPodHost(item.podId, entry.permissions, app, theme, entry.i18nDir)
            hosts[item.podId] = host
            app.podHosts.addStanding(host)
        }
    }

    /** The surface for [kind]; `null` for [SurfaceKind.NONE]. */
    private fun surfaceOf(kind: SurfaceKind): OverlaySurface? = when (kind) {
        SurfaceKind.NONE -> null
        SurfaceKind.SECOND_SCREEN -> secondScreen
        SurfaceKind.FLOATING -> floating
    }
}
