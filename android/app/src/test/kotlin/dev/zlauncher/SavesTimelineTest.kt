package dev.zlauncher

import dev.zlauncher.core.nativecore.SaveFileView
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.core.nativecore.SaveVersion
import dev.zlauncher.core.nativecore.ScopeRef
import dev.zlauncher.pods.builtin.saves.readable
import dev.zlauncher.pods.builtin.saves.timeline
import dev.zlauncher.pods.builtin.saves.visibleScopes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the screen of a game's saves lists (RF-60). */
class SavesTimelineTest {
    /** A version [id] taken at [at]. */
    private fun version(id: Long, at: Long) = SaveVersion(id, at, "manual", null, false, 1u, 1u)

    /** A place named [location] with [files] files and [versions], out of reach when [unreachable] says why. */
    private fun place(location: String, files: Int, versions: List<SaveVersion>, unreachable: String? = null) = SaveScope(
        ScopeRef("emu", location, null), "Emu", location, "shared", "ps2", null,
        List(files) { SaveFileView("f$it", 1u, 0) }, files.toULong(), versions, null, null, unreachable,
    )

    /** The versions of two places mix in one list, the latest first. */
    @Test
    fun theVersionsOfEveryPlaceMakeOneListNewestFirst() {
        val cards = place("cards", 1, listOf(version(3, 30), version(1, 10)))
        val states = place("states", 1, listOf(version(2, 20)))
        assertEquals(listOf(3L, 2L, 1L), timeline(listOf(cards, states)).map { it.version.id })
    }

    /** An empty place is left out; one out of reach stays, so the user can be told why, but cannot be copied. */
    @Test
    fun emptyPlacesAreHiddenAndClosedOnesStayButCannotBeCopied() {
        val empty = place("empty", 0, emptyList())
        val closed = place("closed", 0, emptyList(), "SHIZUKU_NOT_RUNNING")
        val full = place("full", 2, emptyList())
        assertEquals(listOf(closed, full), visibleScopes(listOf(empty, closed, full)))
        assertFalse(readable(closed))
        assertTrue(readable(full))
    }
}
