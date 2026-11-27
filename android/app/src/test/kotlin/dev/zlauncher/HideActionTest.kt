package dev.zlauncher

import dev.zlauncher.nav.HideAction
import dev.zlauncher.nav.hideActionIn
import org.junit.Assert.assertEquals
import org.junit.Test

/** Which hide entry a game menu offers. */
class HideActionTest {
    /** In the Hidden folder the games are shown again instead of hidden. */
    @Test
    fun hiddenFolderOffersShow() {
        assertEquals(HideAction.SHOW, hideActionIn("@hidden"))
    }

    /** Everywhere else the games are visible, so the entry hides them. */
    @Test
    fun otherFoldersOfferHide() {
        assertEquals(HideAction.HIDE, hideActionIn("@favorites"))
        assertEquals(HideAction.HIDE, hideActionIn("snes"))
        assertEquals(HideAction.HIDE, hideActionIn(null))
    }
}
