package dev.zlauncher

import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.GameKind
import dev.zlauncher.pods.GameBadgeItem
import dev.zlauncher.pods.TileBadges
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The badges on the game tiles (RF-79): the first one of the Pods, read once per tick. */
class TileBadgesTest {
    /** A game with [id]. */
    private fun game(id: Long) = GameEntry(id, "t", "snes", "SNES", GameKind.ROM, false, "t", null, null, null, null, false)

    /** The first badge wins, a game without badges has none, and the same tick does not ask the Pods again. */
    @Test
    fun firstBadgeKeptForTheTick() = runBlocking {
        var reads = 0
        var text = "12/40"
        val badges = TileBadges { g ->
            reads++
            if (g.id == 1L) listOf(GameBadgeItem("a", text), GameBadgeItem("b", "other")) else emptyList()
        }
        assertEquals("12/40", badges.of(game(1), 0))
        assertEquals("12/40", badges.of(game(1), 0))
        assertEquals(1, reads)
        assertNull(badges.of(game(2), 0))
        text = "13/40"
        assertEquals("13/40", badges.of(game(1), 1))
        assertEquals(3, reads)
    }
}
