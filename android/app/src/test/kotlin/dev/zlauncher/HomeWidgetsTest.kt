package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.HomeWidget
import dev.zlauncher.ui.home.widgetKey
import dev.zlauncher.ui.settings.toggled
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The Home widgets (RF-64): the choice kept by the core, the switches of the page. */
class HomeWidgetsTest {
    /** The widgets turned on come back in order; an empty library has no random game. */
    @Test
    fun choiceRoundTrips() {
        val core = Core(Files.createTempDirectory("zl-widgets-test").resolve("data").toString())
        assertEquals(emptyList<HomeWidget>(), core.homeWidgets())
        core.setHomeWidgets(listOf(HomeWidget.TODAY, HomeWidget.CLOCK))
        assertEquals(listOf(HomeWidget.TODAY, HomeWidget.CLOCK), core.homeWidgets())
        assertNull(core.randomGame(3uL))
        assertNull(core.randomScreenshot(3uL))
    }

    /** A switch adds or removes one widget and keeps the page order; keys differ per widget. */
    @Test
    fun switchesKeepThePageOrder() {
        val on = toggled(listOf(HomeWidget.TODAY), HomeWidget.CLOCK, true)
        assertEquals(listOf(HomeWidget.CLOCK, HomeWidget.TODAY), on)
        assertEquals(listOf(HomeWidget.CLOCK), toggled(on, HomeWidget.TODAY, false))
        assertNotEquals(widgetKey(HomeWidget.CLOCK), widgetKey(HomeWidget.IMAGE))
    }
}
