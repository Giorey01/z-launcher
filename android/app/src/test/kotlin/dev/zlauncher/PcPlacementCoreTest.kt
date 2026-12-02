package dev.zlauncher

import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.PcAddResult
import dev.zlauncher.core.nativecore.PcGameRequest
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.core.nativecore.SecretStore
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.pcgames.PC_REFUSAL_CODES
import dev.zlauncher.pcgames.PcRefusalAction
import dev.zlauncher.pcgames.addPcGame
import dev.zlauncher.pcgames.pcRefusalAction
import dev.zlauncher.pods.AppPodHost
import dev.zlauncher.pods.PERMISSION_PC_GAMES_ADD
import dev.zlauncher.pods.PcGameAddRequest
import dev.zlauncher.pods.PcGameAddResult
import dev.zlauncher.pods.PcGameCodes
import dev.zlauncher.ui.theme.toZTheme
import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Adding a PC game into a client's folder under `Android/data` through the real Rust core, with a fake privileged file
 * service (`docs/spec/pc-games.md` §3.6): the same app function the button and the Pods call, with the cases of
 * `fixtures/pc_games/expected.json`.
 */
class PcPlacementCoreTest {
    /** The shared fixtures folder. */
    private val fixtures = File(checkNotNull(System.getProperty("zl.fixturesDir")), "pc_games")

    /** The `placement` part of the fixture. */
    private val case = JSONObject(File(fixtures, "expected.json").readText()).getJSONObject("placement")

    /** The key store of a test: a map. */
    private class MapSecrets : SecretStore {
        /** What was stored. */
        private val values = mutableMapOf<String, String>()

        override fun get(name: String): String? = values[name]

        override fun set(name: String, value: String?): Boolean {
            if (value == null) values.remove(name) else values[name] = value
            return true
        }
    }

    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A device: a core with a games folder, DroidDeck's storage set to a restricted place, and a game folder to add. */
    private inner class Device {
        /** The folder of everything. */
        val dir: File = Files.createTempDirectory("zl-placement-core-test").toFile()

        /** The library folder; `windows/` gets the game file. */
        val games = File(dir, "Games").also { it.mkdirs() }

        /** The core, as the app opens it. */
        val provider = CoreProvider(File(dir, "data"), MapSecrets())

        /** The restricted storage folder, which does not exist (the core cannot write it). */
        val storage = File(case.getJSONObject("plan").getString("volume"), case.getJSONObject("plan").getString("storage_rel"))

        /** The game folder, a copy of the fixture under `Download`. */
        val source = File(dir, "Download/Super_Meat_Boy").also {
            File(fixtures, "folders/${case.getJSONObject("plan").getString("folder")}").copyRecursively(it)
        }

        init {
            runBlocking {
                provider.call {
                    it.addRoot(games.path, null)
                    it.setPcStorage("droiddeck", storage.path)
                }
            }
        }

        /** The request to add [source] for DroidDeck. */
        val request = PcGameRequest(source.path, null, null, "droiddeck", null, null)

        /** Runs the app's add with an environment of [state] and [files]. */
        fun add(state: ShizukuState, files: FakePlacementFiles?): PcAddResult =
            runBlocking { provider.addPcGame(request, Quiet, FakePlacementEnv(state, files)) }

        /** The game file the fixture names, as lines; `null` when there is none. */
        fun gameFile(): List<String>? =
            File(games, "windows/${case.getJSONObject("plan").getString("game_file")}").takeIf { it.isFile }?.readLines()
    }

    /** The lines the game file must have, with the target of the placement filled in. */
    private fun wantedLines(device: Device): List<String> {
        val lines = case.getJSONObject("plan").getJSONArray("lines")
        val target = File(device.storage, device.source.name).path
        return (0 until lines.length()).map { lines.getString(it).replace("{target}", target) }
    }

    /** A plan is carried out with the service (nothing renames across volumes, so a copy and a delete) and the core finishes the add. */
    @Test
    fun theCoreAsksTheAppPlacesAndTheCoreFinishes() {
        val device = Device()
        val files = FakePlacementFiles(renames = false)
        val result = device.add(ShizukuState.READY, files)
        assertTrue(result.toString(), result is PcAddResult.Added)
        val target = File(device.storage, "Super_Meat_Boy").path
        assertEquals(listOf("begin ${device.source.path} $target", "rename", "copy", "deleteSource", "end"), files.calls)
        assertEquals(wantedLines(device), device.gameFile())
        val id = (result as PcAddResult.Added).gameId
        assertTrue(runBlocking { device.provider.call { it.games("windows") } }.any { it.id == id })
    }

    /** The copy setting travels to the service: no rename, no delete. */
    @Test
    fun theCopySettingReachesTheService() {
        val device = Device()
        runBlocking { device.provider.call { it.setPcCopyInsteadOfMove(true) } }
        val files = FakePlacementFiles(renames = true)
        assertTrue(device.add(ShizukuState.READY, files) is PcAddResult.Added)
        assertEquals(listOf("copy"), files.calls.filter { it == "copy" || it == "rename" || it == "deleteSource" })
    }

    /** Without a ready Shizuku the add is refused with its code; nothing is touched and no game file is written. */
    @Test
    fun shizukuThatIsNotReadyRefusesBeforeAnythingMoves() {
        val expected = mapOf(
            ShizukuState.NOT_INSTALLED to PcGameCodes.SHIZUKU_NOT_INSTALLED,
            ShizukuState.NOT_RUNNING to PcGameCodes.SHIZUKU_NOT_RUNNING,
            ShizukuState.NO_PERMISSION to PcGameCodes.SHIZUKU_NO_PERMISSION,
        )
        for ((state, code) in expected) {
            val device = Device()
            val files = FakePlacementFiles()
            val result = device.add(state, files) as PcAddResult.Refused
            assertEquals(code, result.code)
            assertTrue(result.code in PC_REFUSAL_CODES)
            assertTrue(files.calls.isEmpty())
            assertEquals(null, device.gameFile())
            assertTrue(File(device.source, "Game.exe").isFile)
        }
        assertEquals(PcRefusalAction.REQUEST_SHIZUKU, pcRefusalAction(PcGameCodes.SHIZUKU_NO_PERMISSION))
        assertEquals(PcRefusalAction.OPEN_SHIZUKU, pcRefusalAction(PcGameCodes.SHIZUKU_NOT_INSTALLED))
        assertEquals(PcRefusalAction.OPEN_SHIZUKU, pcRefusalAction(PcGameCodes.SHIZUKU_NOT_RUNNING))
    }

    /** A failed placement is refused with its code, writes no game file, and a later add (service fixed) works. */
    @Test
    fun aFailedPlacementWritesNothingAndCanBeRetried() {
        val device = Device()
        val broken = FakePlacementFiles(failAt = "copy" to "IO")
        assertEquals("move_failed", (device.add(ShizukuState.READY, broken) as PcAddResult.Refused).code)
        assertTrue(broken.calls.contains("deleteTarget"))
        assertFalse(broken.calls.contains("deleteSource"))
        assertEquals(null, device.gameFile())
        assertEquals("storage_unreachable", (device.add(ShizukuState.READY, null) as PcAddResult.Refused).code)
        assertTrue(device.add(ShizukuState.READY, FakePlacementFiles()) is PcAddResult.Added)
        assertEquals("already_added", (device.add(ShizukuState.READY, FakePlacementFiles()) as PcAddResult.Refused).code)
    }

    /** The Pod call goes through the same function: the Pod gets the game, or the Shizuku codes as constants it can read. */
    @Test
    fun podsGetTheSamePlacementAndTheSameCodes() {
        val device = Device()
        var state = ShizukuState.NOT_INSTALLED
        val host = AppPodHost(
            podId = "test.pod",
            permissions = setOf(PERMISSION_PC_GAMES_ADD),
            app = null,
            theme = runBlocking { device.provider.call { it.activeTheme() } }.toZTheme(1),
            addPc = { request -> device.provider.addPcGame(request, Quiet, FakePlacementEnv(state, FakePlacementFiles())) },
        )
        val ask = PcGameAddRequest(device.source.path, client = "droiddeck")
        val refused = runBlocking { host.addPcGame(ask) } as PcGameAddResult.Refused
        assertEquals(PcGameCodes.SHIZUKU_NOT_INSTALLED, refused.code)
        assertEquals("shizuku_not_installed", PcGameCodes.SHIZUKU_NOT_INSTALLED)
        assertEquals("shizuku_not_running", PcGameCodes.SHIZUKU_NOT_RUNNING)
        assertEquals("shizuku_no_permission", PcGameCodes.SHIZUKU_NO_PERMISSION)
        state = ShizukuState.READY
        assertTrue(runBlocking { host.addPcGame(ask) } is PcGameAddResult.Added)
        assertEquals(wantedLines(device), device.gameFile())
    }

    /** The storage settings the screen shows: the folder is restricted, the default of each volume is the fixture's. */
    @Test
    fun settingsKnowRestrictionAndDefaultStorage() {
        val device = Device()
        val clients = runBlocking { device.provider.call { it.pcClients(listOf("com.droiddeck.launcher")) } }
        assertTrue(clients.single().storageRestricted)
        val defaults = case.getJSONObject("default_storage")
        val volumes = defaults.getJSONArray("volumes").let { a -> (0 until a.length()).map { a.getString(it) } }
        val want = defaults.getJSONArray("paths").let { a -> (0 until a.length()).map { a.getString(it) } }
        assertEquals(want, runBlocking { device.provider.call { it.pcDefaultStorages(defaults.getString("client"), volumes) } })
        assertEquals(emptyList<String>(), runBlocking { device.provider.call { it.pcDefaultStorages(defaults.getString("without_default"), volumes) } })
        val restricted = case.getJSONArray("restricted")
        for (i in 0 until restricted.length()) {
            val entry = restricted.getJSONObject(i)
            runBlocking { device.provider.call { it.setPcStorage("droiddeck", entry.getString("path")) } }
            val now = runBlocking { device.provider.call { it.pcClients(listOf("com.droiddeck.launcher")) } }.single()
            assertEquals(entry.getString("path"), entry.getBoolean("restricted"), now.storageRestricted)
        }
    }
}
