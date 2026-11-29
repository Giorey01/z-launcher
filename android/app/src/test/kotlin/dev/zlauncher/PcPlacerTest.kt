package dev.zlauncher

import dev.zlauncher.core.nativecore.PcPlacement
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.pcgames.PcPlacer
import dev.zlauncher.pcgames.PlacementCodes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The app's side of placing a game folder through Shizuku (`docs/spec/pc-games.md` §3.6), with a fake privileged file service. */
class PcPlacerTest {
    /** A plan: a folder in Download to a folder of DroidDeck, moved or copied. */
    private fun plan(copy: Boolean = false) = PcPlacement(
        "droiddeck", "Game", "/storage/emulated/0/Download/Game",
        "/storage/ABCD-1234/Android/data/com.droiddeck.launcher/files/steam/Game", "Game.exe", copy,
    )

    /** Places [plan] with [files] on a Shizuku that is ready. */
    private fun place(plan: PcPlacement, files: FakePlacementFiles) = PcPlacer.place(plan, FakePlacementEnv(ShizukuState.READY, files))

    /** The paths of [plan], as the service is told them. */
    private val begin = "begin /storage/emulated/0/Download/Game /storage/ABCD-1234/Android/data/com.droiddeck.launcher/files/steam/Game"

    /** Each state of Shizuku that is not ready is its own code and the service is never touched. */
    @Test
    fun aShizukuThatIsNotReadyIsACodeAndTouchesNothing() {
        val expected = mapOf(
            ShizukuState.NOT_INSTALLED to "shizuku_not_installed",
            ShizukuState.NOT_RUNNING to "shizuku_not_running",
            ShizukuState.NO_PERMISSION to "shizuku_no_permission",
        )
        for ((state, code) in expected) {
            val files = FakePlacementFiles()
            assertEquals(code, PcPlacer.place(plan(), FakePlacementEnv(state, files)))
            assertEquals(emptyList<String>(), files.calls)
        }
        assertNull(PcPlacer.shizukuCode(ShizukuState.READY))
        assertEquals(expected.values.toSet(), PlacementCodes.ALL.toSet())
    }

    /** A service that does not start is `storage_unreachable`. */
    @Test
    fun aServiceThatDoesNotStartIsUnreachable() {
        assertEquals("storage_unreachable", PcPlacer.place(plan(), FakePlacementEnv(ShizukuState.READY, null)))
    }

    /** A move on one volume is a rename: no copy, nothing deleted, and the placement is ended. */
    @Test
    fun aMoveOnTheSameVolumeIsARename() {
        val files = FakePlacementFiles(renames = true)
        assertNull(place(plan(), files))
        assertEquals(listOf(begin, "rename", "end"), files.calls)
    }

    /** A move across volumes copies, then deletes the source only after the copy. */
    @Test
    fun aMoveAcrossVolumesCopiesThenDeletesTheSource() {
        val files = FakePlacementFiles(renames = false)
        assertNull(place(plan(), files))
        assertEquals(listOf(begin, "rename", "copy", "deleteSource", "end"), files.calls)
    }

    /** "Copy instead of move" never renames and never deletes the source. */
    @Test
    fun copyInsteadOfMoveKeepsTheSource() {
        val files = FakePlacementFiles(renames = true)
        assertNull(place(plan(copy = true), files))
        assertEquals(listOf(begin, "copy", "end"), files.calls)
    }

    /** A failed copy removes what it left and is `move_failed`; the source is never deleted. */
    @Test
    fun aFailedCopyCleansTheTargetAndKeepsTheSource() {
        val files = FakePlacementFiles(failAt = "copy" to "IO")
        assertEquals("move_failed", place(plan(), files))
        assertEquals(listOf(begin, "rename", "copy", "deleteTarget", "end"), files.calls)
    }

    /** A folder Android refuses to let Shizuku write is the storage's fault, `storage_unreachable`. */
    @Test
    fun deniedIsTheStoragesFault() {
        assertEquals("storage_unreachable", place(plan(), FakePlacementFiles(failAt = "copy" to "DENIED")))
        assertEquals("storage_unreachable", place(plan(), FakePlacementFiles(failAt = begin to "DENIED")))
    }

    /** A target that is taken, or a source that is gone, is `move_failed` and nothing else is called. */
    @Test
    fun aTakenTargetOrMissingSourceIsMoveFailed() {
        for (code in listOf("IO", "NOT_FOUND", "INVALID")) {
            val files = FakePlacementFiles(failAt = begin to code)
            assertEquals("move_failed", place(plan(), files))
            assertEquals(listOf(begin, "end"), files.calls)
        }
    }

    /** A source that cannot be deleted after a good copy is `move_failed` (both copies stay, as in the core's own move). */
    @Test
    fun aSourceThatCannotBeDeletedIsMoveFailed() {
        val files = FakePlacementFiles(failAt = "deleteSource" to "IO")
        assertEquals("move_failed", place(plan(), files))
        assertEquals(listOf(begin, "rename", "copy", "deleteSource", "end"), files.calls)
    }

    /** A rename that throws falls back to the copy instead of failing the add. */
    @Test
    fun aRenameThatFailsFallsBackToTheCopy() {
        val files = FakePlacementFiles(failAt = "rename" to "IO")
        assertNull(place(plan(), files))
        assertEquals(listOf(begin, "rename", "copy", "deleteSource", "end"), files.calls)
    }
}
