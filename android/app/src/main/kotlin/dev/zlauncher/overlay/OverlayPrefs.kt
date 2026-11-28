package dev.zlauncher.overlay

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.pods.overlayKey
import dev.zlauncher.pods.overlaySlots
import kotlinx.coroutines.launch

/** One overlay as the settings list it. */
data class OverlaySetting(
    /** The key the overlay is stored under. */
    val key: String,
    /** The name to show. */
    val label: String,
    /** Whether the user wants it. */
    val on: Boolean,
)

/**
 * The user's choices about overlays, kept by the core (`docs/spec/overlay.md` §3): the master switch, which overlays are
 * on and their order. The Pods say which overlays exist; the core puts them in the order the user gave. The state is
 * read again after each change, so the settings page and the host always see what is stored.
 */
class OverlayPrefs(private val app: AppViewModel) {
    /** The master switch. */
    var enabled by mutableStateOf(false)
        private set

    /** The overlays the installed Pods declare, in the user's order. */
    var entries by mutableStateOf<List<OverlaySetting>>(emptyList())
        private set

    /** Reads the choices from the core again (also when the set of Pods may have changed). */
    fun reload() {
        app.viewModelScope.launch { load() }
    }

    /** Reads the choices from the core now and returns when [enabled] and [entries] are current. */
    suspend fun load() = guarded { read() }

    /** Turns overlays on or off as a whole. */
    fun turnAll(on: Boolean) = change { it.setOverlaysEnabled(on) }

    /** Turns the overlay [key] on or off. */
    fun setOn(key: String, on: Boolean) = change { it.setOverlayOn(key, on) }

    /** Puts the overlay [key] at [position] (0 is the first). */
    fun moveTo(key: String, position: Int) {
        val known = knownKeys()
        change { it.moveOverlay(key, position.toUInt(), known) }
    }

    /** The keys of the overlays the installed Pods declare. */
    private fun knownKeys(): List<String> = app.zl.pods.overlaySlots().map { it.key }

    /** Runs a change in the core, then reads the state again. */
    private fun change(block: (Core) -> Unit) {
        app.viewModelScope.launch {
            guarded {
                app.zl.core.call(block)
                read()
            }
        }
    }

    /** Reads the switch and the order; the labels come from the Pods' declarations. */
    private suspend fun read() {
        val known = knownKeys()
        val (switch, choices) = app.zl.core.call { it.overlaysEnabled() to it.overlayChoices(known) }
        val labels = app.zl.pods.overlaySlots().associate { it.key to labelOf(it) }
        enabled = switch
        entries = choices.map { OverlaySetting(it.key, labels[it.key] ?: it.key, it.on) }
    }

    /** The label of [item] in the app's language; the key when the Pod's label fails. */
    private fun labelOf(item: dev.zlauncher.pods.OverlayItem): String =
        runCatching { item.slot.label(app.zl) }.getOrDefault(overlayKey(item.podId, item.slot.id))

    /** Runs [block]; a core error becomes the message of the app. */
    private suspend fun guarded(block: suspend () -> Unit) {
        try {
            block()
        } catch (e: CoreException) {
            app.message = e.toMessage()
        }
    }
}
