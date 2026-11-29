package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.SteamPresence
import dev.zlauncher.core.nativecore.SteamProblem
import dev.zlauncher.ui.social.friendKey
import dev.zlauncher.ui.social.presenceColor
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The social panel (RF-69): what the core answers without an account, and the colours of the states. */
class SocialPanelTest {
    /** Without a key the core says so instead of calling Steam. */
    @Test
    fun noAccountIsNotSet() {
        val core = Core(Files.createTempDirectory("zl-social-test").resolve("data").toString())
        val friends = core.steamFriends()
        assertTrue(friends.friends.isEmpty())
        assertEquals(SteamProblem.NOT_SET, friends.problem)
    }

    /** Playing wins over the state; offline, away and online have their own colours; keys are per friend. */
    @Test
    fun presenceColoursAndKeys() {
        val playing = presenceColor(SteamPresence.ONLINE, playing = true)
        assertEquals(playing, presenceColor(SteamPresence.OFFLINE, playing = true))
        val colours = setOf(
            playing,
            presenceColor(SteamPresence.OFFLINE, false),
            presenceColor(SteamPresence.AWAY, false),
            presenceColor(SteamPresence.ONLINE, false),
        )
        assertEquals(4, colours.size)
        assertEquals(presenceColor(SteamPresence.BUSY, false), presenceColor(SteamPresence.SNOOZE, false))
        assertNotEquals(friendKey(1uL), friendKey(2uL))
    }
}
