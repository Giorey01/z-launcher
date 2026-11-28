package dev.zlauncher.pods

import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.ui.theme.ZTheme

/**
 * Events dispatched by the launcher host to active Pods (§8).
 * Note: [GameStarted], [GameEnded], and [LibraryChanged] require the `library.read` permission.
 */
sealed interface PodEvent {
    /**
     * A game has started running. API 4 adds the [emulator] and the [display]; a Pod of API 3 reads only [game]. A Pod
     * with an overlay gets it whether or not one of its screens is open.
     */
    data class GameStarted(
        /** The game that started running. */
        val game: GameEntry,
        /** Package of the emulator or app the game was started through, `null` when the launcher does not know it. */
        val emulator: String? = null,
        /** Id of the display the game runs on. */
        val display: Int = 0,
    ) : PodEvent

    /**
     * A game session has concluded after [seconds] of active gameplay. A Pod with a screen or a tab open gets it, and
     * so does a Pod with an overlay (API 4), open or not.
     */
    data class GameEnded(
        /** The game that ended. */
        val game: GameEntry,
        /** Active session duration in seconds. */
        val seconds: Long,
    ) : PodEvent

    /** Games or folders have been rescanned, added, or modified for [platformIds]. */
    data class LibraryChanged(
        /** Identifiers of affected platforms. */
        val platformIds: Set<String>,
    ) : PodEvent

    /** The active theme or visual settings have changed. */
    data class ThemeChanged(
        /** The newly applied visual theme. */
        val theme: ZTheme,
    ) : PodEvent
}
