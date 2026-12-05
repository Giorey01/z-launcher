package dev.zlauncher

import dev.zlauncher.core.nativecore.ClientImportProblem
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.ui.settings.toMessage
import java.io.File
import java.nio.file.Files
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The Steam games installed in DroidDeck come into the library, through the real Rust library and `fixtures/steam_manifests`. */
class ClientLibraryCoreTest {
    /** The shared fixture. */
    private val fixtures = File(checkNotNull(System.getProperty("zl.fixturesDir")), "steam_manifests")

    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** The games the fixture says are fully installed, by name. */
    private fun installedNames(): List<String> {
        val apps = JSONObject(File(fixtures, "expected.json").readText()).getJSONArray("apps")
        return (0 until apps.length()).map { apps.getJSONObject(it) }
            .filter { it.optBoolean("installed", false) }
            .map { it.getString("name") }
    }

    /** A card holding DroidDeck's library imports the installed games once; a card without it says nothing was found. */
    @Test
    fun installedGamesComeInOnce() {
        val dir = Files.createTempDirectory("zl-client-test").toFile()
        val card = File(dir, "card")
        fixtures.copyRecursively(File(card, "Android/data/com.droiddeck.launcher/files/steam/steamapps"))
        val core = Core(File(dir, "data").path).also { it.addRoot(File(dir, "Games").also(File::mkdirs).path, null) }
        val empty = File(dir, "empty").also { it.mkdirs() }.path
        assertEquals(ClientImportProblem.NOT_FOUND, core.importClientGames("droiddeck", listOf(empty), Quiet).problem)
        val first = core.importClientGames("droiddeck", listOf(empty, card.path), Quiet)
        assertNull(first.problem)
        assertEquals(installedNames().size.toUInt(), first.added)
        assertEquals(R.string.msg_client_games_imported, first.toMessage().res)
        val again = core.importClientGames("droiddeck", listOf(card.path), Quiet)
        assertEquals(0u, again.added)
        assertEquals(first.added, again.present)
        assertEquals(installedNames().size, core.games("steam").size)
    }
}
