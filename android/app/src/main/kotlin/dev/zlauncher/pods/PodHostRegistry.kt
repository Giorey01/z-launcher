package dev.zlauncher.pods

import dev.zlauncher.core.nativecore.GameEntry

/**
 * The hosts that get the launcher's events (§8): those of the Pod screens and tabs on screen, and the standing hosts of
 * the Pods with an overlay (API 4), which are listening for as long as a game is being played, open or not. A game
 * started or ended (counted when the launcher comes back from it) reaches all of them.
 */
class PodHostRegistry {
    /** The hosts on screen; touched from the main thread only. */
    private val hosts = mutableSetOf<AppPodHost>()

    /** The hosts of the overlays during a game; touched from the main thread only. */
    private val standing = mutableSetOf<AppPodHost>()

    /** [host] is on screen: it gets the events until [remove]. */
    fun add(host: AppPodHost) {
        hosts += host
    }

    /** [host] left the screen. */
    fun remove(host: AppPodHost) {
        hosts -= host
    }

    /** [host] belongs to an overlay of a game in progress: it gets the events until [removeStanding]. */
    fun addStanding(host: AppPodHost) {
        standing += host
    }

    /** The game of the overlay [host] is over: it stops getting the events. */
    fun removeStanding(host: AppPodHost) {
        standing -= host
    }

    /** How many hosts are listening: on screen or standing. */
    fun size(): Int = (hosts + standing).size

    /** Tells the hosts listening that [game] started through [emulator] on the display [display]. */
    fun announceGameStarted(game: GameEntry, emulator: String?, display: Int) {
        for (host in (hosts + standing)) host.dispatchEvent(PodEvent.GameStarted(game, emulator, display))
    }

    /**
     * Tells the hosts listening that the game [gameId] ended after [seconds]. [find] looks the game up and is only called
     * when somebody is listening; a game it cannot find is not announced.
     */
    suspend fun announceGameEnded(gameId: Long, seconds: Long, find: suspend (Long) -> GameEntry?) {
        val listening = hosts + standing
        if (listening.isEmpty()) return
        val game = find(gameId) ?: return
        for (host in listening) host.dispatchEvent(PodEvent.GameEnded(game, seconds))
    }
}
