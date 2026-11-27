package dev.zlauncher

import dev.zlauncher.ui.info.contentEntryKey
import dev.zlauncher.ui.pad.FocusMemory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Where a header (dock, tab row, pill bar) leads down to, in a lazy list or grid below it. */
class FocusEntryTest {
    /** With nothing focused yet, the first element on screen is the entry. */
    @Test
    fun entersAtTheFirstVisibleWhenNothingWasFocused() {
        assertEquals("a", FocusMemory().entryKey(listOf("a", "b")))
    }

    /** The element focused last wins when it is still on screen. */
    @Test
    fun entersAtTheLastFocusedVisible() {
        val memory = FocusMemory()
        memory.noteFocused("b")
        memory.noteFocused("c")
        assertEquals("c", memory.entryKey(listOf("a", "b", "c")))
    }

    /** A remembered element that scrolled off, or is gone, is skipped for the latest one that is still on screen. */
    @Test
    fun skipsRememberedElementsThatAreNotOnScreen() {
        val memory = FocusMemory()
        memory.noteFocused("b")
        memory.noteFocused("z")
        assertEquals("b", memory.entryKey(listOf("a", "b")))
        assertEquals("a", memory.entryKey(listOf("a", "q")))
    }

    /** Down from a game-sheet tab leads to the first stop of that tab; a Pod's tab keeps the default search. */
    @Test
    fun sheetTabsLeadToTheirFirstStop() {
        assertEquals("info:play", contentEntryKey(0))
        assertEquals("act:add", contentEntryKey(1))
        assertNull(contentEntryKey(2))
    }

    /** Nothing on screen, no entry: the caller keeps the default search. */
    @Test
    fun hasNoEntryWhenNothingIsShown() {
        val memory = FocusMemory()
        memory.noteFocused("a")
        assertNull(memory.entryKey(emptyList()))
    }
}
