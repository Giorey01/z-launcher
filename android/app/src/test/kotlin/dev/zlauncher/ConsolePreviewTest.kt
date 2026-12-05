package dev.zlauncher

import dev.zlauncher.ui.hero.consolePreviewUri
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Which console picture the top screen shows for a platform folder. */
class ConsolePreviewTest {
    /** The pictures the assets folder holds in this test. */
    private val available = setOf("wiiu.webp", "n3ds.webp", "pc.webp")

    /** A platform with a picture gets its asset URI, whatever the case of its id. */
    @Test
    fun platformWithAPictureGetsItsAsset() {
        assertEquals("file:///android_asset/consoles/wiiu.webp", consolePreviewUri("wiiu", available))
        assertEquals("file:///android_asset/consoles/n3ds.webp", consolePreviewUri("N3DS", available))
    }

    /** Windows, Steam and the PC group folder all show the handheld PC picture. */
    @Test
    fun pcFoldersShareOnePicture() {
        for (id in listOf("windows", "steam", "pcgames")) {
            assertEquals("file:///android_asset/consoles/pc.webp", consolePreviewUri(id, available))
        }
    }

    /** A folder without a picture (an engine) gets none, so the theme's hero picture is drawn. */
    @Test
    fun folderWithoutAPictureGetsNone() {
        assertNull(consolePreviewUri("scummvm", available))
    }
}
