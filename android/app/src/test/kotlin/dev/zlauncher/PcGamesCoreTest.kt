package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.PcAddResult
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.core.nativecore.PcGameRequest
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.pcgames.PC_REFUSAL_CODES
import dev.zlauncher.pcgames.PcRefusalAction
import dev.zlauncher.pcgames.pcRefusalAction
import dev.zlauncher.pcgames.pcRefusalMessage
import dev.zlauncher.pcgames.pickPcClient
import java.io.File
import java.nio.file.Files
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The PC games calls the app makes, through the real Rust library and the cases of `fixtures/pc_games`. */
class PcGamesCoreTest {
    /** The shared fixture. */
    private val fixtures = File(checkNotNull(System.getProperty("zl.fixturesDir")), "pc_games")

    /** The cases of the fixture. */
    private val doc = JSONObject(File(fixtures, "expected.json").readText())

    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A device: a core with one games folder, a place for the client's games and a place for downloads. */
    private class Device {
        /** The folder of everything. */
        val dir: File = Files.createTempDirectory("zl-pc-test").toFile()

        /** The folder of the library, where `windows/` gets the game file. */
        val games = File(dir, "Games").also { it.mkdirs() }

        /** The folder DroidDeck would scan. */
        val storage = File(dir, "PC Games").also { it.mkdirs() }

        /** The core, with the games folder added. */
        val core = Core(File(dir, "data").path).also { it.addRoot(games.path, null) }

        /** Copies the fixture folder [case] (`single/Super_Meat_Boy`) into [into] and returns the copy. */
        fun copyFixture(fixtures: File, case: String, into: File): File {
            val from = File(fixtures, "folders/$case")
            val to = File(into, from.name)
            from.copyRecursively(to)
            return to
        }
    }

    /** Examining a folder says what the fixture says: title, code and executables with their bits. */
    @Test
    fun examineFollowsTheFixture() {
        val core = Device().core
        val cases = doc.getJSONArray("examine")
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val exam = core.examinePcFolder(File(fixtures, "folders/${case.getString("folder")}").path)
            assertEquals(case.getString("folder"), case.optString("code").ifEmpty { null }, exam.code)
            assertEquals(case.getString("title"), exam.title)
            val want = case.getJSONArray("executables")
            assertEquals(case.getString("folder"), want.length(), exam.executables.size)
            for (j in 0 until want.length()) {
                assertEquals(want.getJSONObject(j).getString("relative"), exam.executables[j].relative)
                assertEquals(want.getJSONObject(j).getInt("bits"), exam.executables[j].bits.toInt())
                assertEquals(want.getJSONObject(j).getString("machine"), exam.executables[j].machine)
            }
        }
    }

    /** Asks the core to add [folder] for [client] (the default client when `null`) and returns the refusal, failing on an add. */
    private fun refusal(device: Device, folder: File, client: String?): PcAddResult.Refused =
        when (val result = device.core.addPcGame(PcGameRequest(folder.path, null, null, client), Quiet)) {
            is PcAddResult.Refused -> result
            is PcAddResult.Added -> error("a game was added")
        }

    /** The codes the core answers with, each one has a text and the codes the pad can act on have their button. */
    @Test
    fun everyRefusalTheCoreMakesHasAText() {
        val device = Device()
        val single = device.copyFixture(fixtures, "single/Super_Meat_Boy", File(device.dir, "Download").also { it.mkdirs() })
        val seen = mutableMapOf<String, PcAddResult.Refused>()
        fun note(refused: PcAddResult.Refused) = seen.put(refused.code, refused)
        note(refusal(device, single, null))
        note(refusal(device, single, "retroarch"))
        note(refusal(device, single, "droiddeck"))
        device.core.setPcStorage("droiddeck", device.storage.path)
        for (case in listOf("installers_only/Setup Only", "not_pe/Fake Game", "several/Two Exes")) {
            note(refusal(device, File(fixtures, "folders/$case"), "droiddeck"))
        }
        val inPlace = device.copyFixture(fixtures, "single/Super_Meat_Boy", device.storage)
        val added = device.core.addPcGame(PcGameRequest(inPlace.path, null, null, "droiddeck"), Quiet)
        val id = (added as PcAddResult.Added).gameId
        note(refusal(device, inPlace, "droiddeck"))
        assertEquals(
            setOf("client_missing", "client_unsupported", "storage_not_set", "no_executable", "not_pe", "ambiguous_executable", "already_added"),
            seen.keys,
        )
        assertTrue(seen.keys.all { it in PC_REFUSAL_CODES })
        seen.keys.forEach { assertNotEquals(it, R.string.msg_pc_unknown, pcRefusalMessage(it).res) }
        assertEquals(id, seen.getValue("already_added").gameId)
        assertEquals(2, seen.getValue("ambiguous_executable").candidates.size)
    }

    /** Each code of the core has its own text; one the app does not know falls back to the unknown text with the code in it. */
    @Test
    fun codesHaveDistinctTextsAndUnknownOnesSayTheCode() {
        val resources = PC_REFUSAL_CODES.map { pcRefusalMessage(it).res }
        assertEquals(resources.size, resources.toSet().size)
        val unknown = pcRefusalMessage("something_new")
        assertEquals(R.string.msg_pc_unknown, unknown.res)
        assertEquals(listOf("something_new"), unknown.args)
        assertEquals(PcRefusalAction.OPEN_SETTINGS, pcRefusalAction("storage_not_set"))
        assertEquals(PcRefusalAction.OPEN_GAME, pcRefusalAction("already_added"))
        assertEquals(PcRefusalAction.NONE, pcRefusalAction("not_pe"))
    }

    /** The client list the settings and the add flow read: DroidDeck is offered when installed, and the pick follows the rules. */
    @Test
    fun clientsAndTheDefaultPick() {
        val core = Device().core
        assertTrue(core.pcClients(emptyList()).isEmpty())
        val clients = core.pcClients(listOf("com.droiddeck.launcher"))
        val droid = clients.single { it.id == "droiddeck" }
        assertEquals("scanned_folder", droid.strategy)
        assertNull(droid.storage)
        assertEquals("droiddeck", pickPcClient(clients, null))
        assertEquals("droiddeck", pickPcClient(clients, "droiddeck"))
        assertNull(pickPcClient(emptyList(), "droiddeck"))
        val two = listOf(PcClient("a", "A", "scanned_folder", null), PcClient("b", "B", "scanned_folder", null))
        assertNull(pickPcClient(two, null))
        assertNull(pickPcClient(two, "gone"))
        assertEquals("b", pickPcClient(two, "b"))
        core.setPcStorage("droiddeck", "/storage/x")
        assertEquals("/storage/x", core.pcClients(listOf("com.droiddeck.launcher")).single().storage)
        core.setPcCopyInsteadOfMove(true)
        assertTrue(core.pcCopyInsteadOfMove())
    }
}
