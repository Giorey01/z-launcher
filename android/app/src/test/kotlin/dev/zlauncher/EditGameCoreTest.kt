package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.MediaKind
import dev.zlauncher.core.nativecore.MediaSource
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.nav.GameTextField
import dev.zlauncher.ui.edit.aspectOf
import dev.zlauncher.ui.edit.maxTyped
import dev.zlauncher.ui.edit.shownText
import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** The editing of a game's title, description and art (RF-20, RF-22), through the real Rust library. */
class EditGameCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A core over one GBA game, a picture on disk, and the game's id. */
    private fun fixture(): Triple<Core, File, Long> {
        val dir = Files.createTempDirectory("zl-edit-test").toFile()
        File(dir, "Games/gba").apply { mkdirs() }.let { File(it, "Alpha (USA).gba").writeText("x") }
        val core = Core(File(dir, "data").path)
        core.addRoot(File(dir, "Games").path, null)
        core.scan(Quiet)
        val picture = File(dir, "mine.png").apply { writeBytes(byteArrayOf(1, 2, 3)) }
        return Triple(core, picture, core.games("gba").single().id)
    }

    /** A description of the user wins and is marked as theirs; a blank one gives the field back. */
    @Test
    fun descriptionIsTheUsersUntilCleared() {
        val (core, _, id) = fixture()
        assertFalse(core.gameDetails(id).descriptionCustom)
        core.setGameDescription(id, " My notes ")
        val edited = core.gameDetails(id)
        assertEquals("My notes", edited.description)
        assertTrue(edited.descriptionCustom)
        assertFalse(edited.titleCustom)
        core.setGameTitle(id, "Mine")
        assertTrue(core.gameDetails(id).titleCustom)
        core.setGameDescription(id, "")
        assertNull(core.gameDetails(id).description)
        assertFalse(core.gameDetails(id).descriptionCustom)
    }

    /** A picked picture becomes the shown cover and a choice; Automatic drops it; a relative path is refused. */
    @Test
    fun pickedCoverIsShownAndAutomaticDropsIt() {
        val (core, picture, id) = fixture()
        assertTrue(core.gameArtChoices(id, MediaKind.ICON).isEmpty())
        core.setGameArt(id, MediaKind.ICON, picture.path)
        val choice = core.gameArtChoices(id, MediaKind.ICON).single()
        assertTrue(choice.shown && choice.chosen)
        assertEquals(MediaSource.USER, choice.source)
        assertEquals(picture.path, core.gameDetails(id).icon)
        core.setGameArt(id, MediaKind.ICON, null)
        assertTrue(core.gameArtChoices(id, MediaKind.ICON).isEmpty())
        try {
            core.setGameArt(id, MediaKind.ICON, "relative.png")
            fail("a relative path is not a file the launcher can show")
        } catch (e: CoreException.InvalidInput) {
            assertNotNull(e)
        }
    }

    /** The box shows all of a title and the end of a long description; logos and heroes are wide, covers square. */
    @Test
    fun textBoxAndPictureShapes() {
        val long = "a".repeat(300) + "END"
        assertEquals(long, shownText(long, GameTextField.TITLE))
        val shown = shownText(long, GameTextField.DESCRIPTION)
        assertTrue(shown.startsWith("…") && shown.endsWith("END"))
        assertTrue(shown.length < long.length)
        assertTrue(maxTyped(GameTextField.DESCRIPTION) > maxTyped(GameTextField.TITLE))
        assertEquals(1f, aspectOf(MediaKind.ICON))
        assertTrue(aspectOf(MediaKind.LOGO) > aspectOf(MediaKind.HERO))
    }
}
