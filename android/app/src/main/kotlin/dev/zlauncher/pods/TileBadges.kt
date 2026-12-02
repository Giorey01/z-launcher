package dev.zlauncher.pods

import dev.zlauncher.core.nativecore.GameEntry

/**
 * The badge a game's tile shows (RF-79): the first badge the Pods give the game, as on its sheet. The texts are kept
 * per game and asked again only after the app comes back to the front ([tick] changes), so scrolling the grid does not
 * make the Pods read their data again for every tile.
 */
class TileBadges(private val source: suspend (GameEntry) -> List<GameBadgeItem>) {
    /** A text and the tick it was read at. */
    private data class Kept(
        /** The tick of the read. */
        val tick: Int,
        /** The text, `null` for no badge. */
        val text: String?,
    )

    /** The texts read so far, by game id. */
    private val kept = HashMap<Long, Kept>()

    /** The text of [game]'s tile at [tick], reading it from the Pods when it is not kept for this tick. */
    suspend fun of(game: GameEntry, tick: Int): String? {
        synchronized(kept) { kept[game.id] }?.takeIf { it.tick == tick }?.let { return it.text }
        val text = source(game).firstOrNull()?.text
        synchronized(kept) { kept[game.id] = Kept(tick, text) }
        return text
    }
}
