package dev.zlauncher.pods

import dev.zlauncher.core.nativecore.GameEntry

/**
 * The game a Pod's overlay (API 4, `docs/spec/overlay.md`) is drawn for: what the launcher knows of the session in
 * progress. It is given to both views of an overlay, so a view needs no event of its own to know which game is on.
 */
data class OverlaySession(
    /** The game that is being played. */
    val game: GameEntry,
    /** Package of the emulator or app the game was started through, `null` when the launcher does not know it. */
    val emulator: String?,
    /** Id of the display the game runs on. */
    val displayId: Int,
    /** When the game was started, in milliseconds since the epoch: the time played so far is "now" minus this. */
    val startedAtMs: Long,
)
