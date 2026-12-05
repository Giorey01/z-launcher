package dev.zlauncher.ui.pad

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember

/**
 * Puts the focus back on the remembered element of a screen whenever the screen appears, [resumeTick]
 * changes (the launcher came back to the foreground) or [ready] turns true (the content loaded).
 * [defaultKey] is used when nothing was focused before, or when the remembered element is no longer there; [scrollTo] brings the element into view first
 * when the screen scrolls (it receives the remembered key).
 */
@Composable
fun FocusRestorer(
    memory: FocusMemory,
    resumeTick: Int,
    ready: Boolean,
    defaultKey: String?,
    scrollTo: suspend (String) -> Unit = {},
) {
    // The element focused when the screen stopped being ready (a menu opened over it). When the menu closes, Compose
    // hands the focus to the first element of the screen (All apps of the dock) before this effect runs, and that
    // element is noted as the last one: the key held here is the one to give the focus back to.
    val held = remember(memory) { arrayOfNulls<String>(1) }
    if (!ready) SideEffect { if (held[0] == null) held[0] = memory.lastKey }
    LaunchedEffect(resumeTick, ready, defaultKey) {
        if (!ready) return@LaunchedEffect
        held[0]?.let { memory.lastKey = it }
        held[0] = null
        defaultKey?.let(memory::defaultTo)
        memory.lastKey?.let { scrollTo(it) }
        // The remembered element may be gone (an app uninstalled, a game hidden, a filter applied): the focus
        // must not be lost (RF-35), so it falls back to the default element.
        if (!memory.restoreSoon() && defaultKey != null && memory.lastKey != defaultKey) {
            memory.lastKey = defaultKey
            scrollTo(defaultKey)
            memory.restoreSoon()
        }
    }
}
