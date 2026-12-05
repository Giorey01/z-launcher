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
import dev.zlauncher.ui.pcgames.parseClientId
import dev.zlauncher.ui.pcgames.parseContainerId
import java.io.File
import java.nio.file.Files
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
        when (val result = device.core.addPcGame(PcGameRequest(folder.path, null, null, client, null, null), Quiet)) {
            is PcAddResult.Refused -> result
            is PcAddResult.Added -> error("a game was added")
            is PcAddResult.NeedsPlacement -> error("a placement was asked for")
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
        val added = device.core.addPcGame(PcGameRequest(inPlace.path, null, null, "droiddeck", null, null), Quiet)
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
        assertEquals(PcRefusalAction.OPEN_SETTINGS, pcRefusalAction("no_container"))
        assertEquals(PcRefusalAction.OPEN_SETTINGS, pcRefusalAction("outside_drives"))
        assertEquals(PcRefusalAction.NONE, pcRefusalAction("needs_client_id"))
        assertEquals(PcRefusalAction.NONE, pcRefusalAction("bad_client_id"))
    }

    /** GameNative and GameHub Lite in the client list: strategy, storage hint, the id flag and the package to open. */
    @Test
    fun idClientsCarryTheirHintsAndFlags() {
        val core = Device().core
        val clients = core.pcClients(listOf("app.gamenative", "gamehub.lite")).associateBy { it.id }
        val native = clients.getValue("gamenative")
        assertEquals("scanned_folder_with_id", native.strategy)
        assertEquals("GameNative/CustomGames", native.storageHint)
        assertFalse(native.needsClientId)
        val hub = clients.getValue("gamehub-lite")
        assertEquals("manual_id", hub.strategy)
        assertTrue(hub.needsClientId)
        assertEquals("gamehub.lite", hub.`package`)
        assertNull(hub.storageHint)
        assertTrue(runCatching { core.setPcStorage("gamehub-lite", "/x") }.isFailure)
    }

    /** The two-step GameHub flow through the FFI, with the cases of the fixture: `needs_client_id` with the exe, `bad_client_id`, then the game. */
    @Test
    fun gameHubAsksForTheIdThenAdds() {
        val device = Device()
        val case = doc.getJSONObject("client_ids").getJSONObject("gamehub")
        val folder = device.copyFixture(fixtures, case.getString("folder"), File(device.dir, "Download").also { it.mkdirs() })
        val client = case.getString("client")
        fun add(clientId: String?) = device.core.addPcGame(PcGameRequest(folder.path, null, null, client, null, clientId), Quiet)
        val first = add(null) as PcAddResult.Refused
        assertEquals("needs_client_id", first.code)
        assertEquals(File(folder, case.getString("exe_in_folder")).path, first.exe)
        assertNotEquals(R.string.msg_pc_unknown, pcRefusalMessage(first.code).res)
        val bad = case.getJSONArray("bad_ids")
        for (i in 0 until bad.length()) assertEquals(bad.getString(i), "bad_client_id", (add(bad.getString(i)) as PcAddResult.Refused).code)
        assertTrue(File(device.games, "windows").list().isNullOrEmpty())
        val added = add(case.getString("client_id_typed")) as PcAddResult.Added
        assertTrue(device.core.games(null).any { it.id == added.gameId })
        val want = case.getJSONArray("lines").let { lines -> (0 until lines.length()).map { lines.getString(it).replace("{folder}", folder.path) } }
        assertEquals(want, File(device.games, "windows/${case.getString("game_file")}").readLines())
    }

    /** GameNative through the FFI: the folder goes to its storage with the id file, and the game file has the fixture's lines. */
    @Test
    fun gameNativePlacesTheFolderAndWritesTheId() {
        val device = Device()
        val case = doc.getJSONObject("client_ids").getJSONObject("gamenative")
        val single = case.getJSONObject("single")
        val storage = File(device.dir, "GameNative/CustomGames").also { it.mkdirs() }
        device.core.setPcStorage(case.getString("client"), storage.path)
        val folder = device.copyFixture(fixtures, single.getString("folder"), File(device.dir, "Download").also { it.mkdirs() })
        val request = PcGameRequest(folder.path, null, null, case.getString("client"), null, null)
        assertTrue(device.core.addPcGame(request, Quiet) is PcAddResult.Added)
        val id = JSONObject(File(storage, "Super_Meat_Boy/.gamenative").readText()).getInt("appId")
        assertTrue(id > 0)
        val lines = single.getJSONArray("lines")
        val want = (0 until lines.length()).map { lines.getString(it).replace("{id}", "$id").replace("{storage}", storage.path) }
        assertEquals(want, File(device.games, "windows/${single.getString("game_file")}").readLines())
    }

    /** The clients that run games in containers: their strategy, drives and container, and the container setting round trip. */
    @Test
    fun containerClientsAndTheirSettings() {
        val core = Device().core
        val packages = listOf("com.winnative.cmod", "com.winlator.cmod")
        val clients = core.pcClients(packages).associateBy { it.id }
        val native = clients.getValue("winnative")
        assertEquals("boot_exe", native.strategy)
        assertTrue(native.needsContainer)
        assertEquals(listOf("D", "F"), native.drives.map { it.letter })
        assertEquals("desktop_shortcut", clients.getValue("winlator-cmod").strategy)
        assertEquals(listOf("D"), clients.getValue("winlator-cmod").drives.map { it.letter })
        assertNull(native.container)
        core.setPcContainer("winnative", 4L)
        assertEquals(4L, core.pcContainer("winnative"))
        assertEquals(4L, core.pcClients(packages).single { it.id == "winnative" }.container)
        core.setPcContainer("winnative", null)
        assertNull(core.pcContainer("winnative"))
        assertTrue(runCatching { core.setPcContainer("droiddeck", 1L) }.isFailure)
        assertTrue(runCatching { core.setPcContainer("winnative", -2L) }.isFailure)
    }

    /** The Windows path of the fixture cases, through the FFI. */
    @Test
    fun windowsPathsFollowTheFixture() {
        val core = Device().core
        val cases = doc.getJSONObject("winpath").getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val want = if (case.isNull("windows")) null else case.getString("windows")
            assertEquals(case.getString("android"), want, core.pcWindowsPath(case.getString("client"), case.getString("android")))
        }
    }

    /** Without a container the core refuses with `no_container`, the code the app has a text for. */
    @Test
    fun noContainerIsRefusedAndHasAText() {
        val device = Device()
        val folder = device.copyFixture(fixtures, "single/Super_Meat_Boy", File(device.dir, "Download").also { it.mkdirs() })
        val refused = refusal(device, folder, "winnative")
        assertEquals("no_container", refused.code)
        assertNotEquals(R.string.msg_pc_unknown, pcRefusalMessage(refused.code).res)
        assertTrue("outside_drives" in PC_REFUSAL_CODES)
    }

    /** The number typed for a container keeps its digits only and is empty when there are none. */
    @Test
    fun containerNumbersKeepDigitsOnly() {
        assertEquals(12L, parseContainerId("12"))
        assertEquals(7L, parseContainerId(" 7a"))
        assertNull(parseContainerId(""))
        assertNull(parseContainerId("x"))
        assertEquals(123456L, parseContainerId("1234567"))
    }

    /** The id typed or pasted loses its blanks (a copied id often has a newline) and is cut at the core's limit. */
    @Test
    fun clientIdsLoseTheirBlanks() {
        assertEquals("7f3a-91c2", parseClientId(" 7f3a-91c2\n"))
        assertEquals("ab", parseClientId("a b"))
        assertEquals("", parseClientId("  "))
        assertEquals(128, parseClientId("x".repeat(300)).length)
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
        assertTrue(droid.hasSteamLibrary)
        assertEquals("droiddeck", pickPcClient(clients, null))
        assertEquals("droiddeck", pickPcClient(clients, "droiddeck"))
        assertNull(pickPcClient(emptyList(), "droiddeck"))
        val two = listOf("a", "b").map {
            PcClient(it, it.uppercase(), "x.$it", "scanned_folder", null, false, null, emptyList(), null, false, null, false, false)
        }
        assertNull(pickPcClient(two, null))
        assertNull(pickPcClient(two, "gone"))
        assertEquals("b", pickPcClient(two, "b"))
        core.setPcStorage("droiddeck", "/storage/x")
        assertEquals("/storage/x", core.pcClients(listOf("com.droiddeck.launcher")).single().storage)
        core.setPcCopyInsteadOfMove(true)
        assertTrue(core.pcCopyInsteadOfMove())
    }
}
