package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.PcAddResult
import dev.zlauncher.core.nativecore.PcGameRequest
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.pcgames.PC_REFUSAL_CODES
import dev.zlauncher.pcgames.toCore
import dev.zlauncher.pods.AppPodHost
import dev.zlauncher.pods.PERMISSION_PC_GAMES_ADD
import dev.zlauncher.pods.PcGameAddRequest
import dev.zlauncher.pods.PcGameAddResult
import dev.zlauncher.pods.PcGameCodes
import dev.zlauncher.ui.theme.toZTheme
import java.io.File
import java.nio.file.Files
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** `PodHost.addPcGame` (API 5): the permission, the answer for each core result, and Pods of older APIs still loading. */
class PodAddPcGameTest {
    /** The shared fixtures folder. */
    private val fixtures = File(checkNotNull(System.getProperty("zl.fixturesDir")))

    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A core with one games folder and a place DroidDeck would scan, and a host that adds games through it. */
    private inner class Device(permissions: Set<String>, val calls: MutableList<PcGameRequest> = mutableListOf()) {
        /** The folder of everything. */
        val dir: File = Files.createTempDirectory("zl-pod-pc-test").toFile()

        /** The folder DroidDeck would scan. */
        val storage = File(dir, "PC Games").also { it.mkdirs() }

        /** The core, with the games folder added. */
        val core = Core(File(dir, "data").path).also { it.addRoot(File(dir, "Games").also { g -> g.mkdirs() }.path, null) }

        /** The host under test; its adder is the core's real call, recorded. */
        val host = AppPodHost(
            podId = "test.pod",
            permissions = permissions,
            app = null,
            theme = core.activeTheme().toZTheme(1),
            addPc = { request ->
                calls += request
                core.addPcGame(request, Quiet).also { check(it !is PcAddResult.NeedsPlacement) { "the fixture storage is writable" } }
            },
        )

        /** A copy of the fixture folder [case] under [storage], so adding it moves nothing. */
        fun fixture(case: String): File = File(fixtures, "pc_games/folders/$case").let { from ->
            File(storage, from.name).also { from.copyRecursively(it) }
        }
    }

    /** Runs the suspend call. */
    private fun add(device: Device, request: PcGameAddRequest): PcGameAddResult = runBlocking { device.host.addPcGame(request) }

    /** A Pod that did not declare `pc_games.add` is refused with `permission_denied` and the core is never called. */
    @Test
    fun undeclaredPermissionIsRefusedBeforeTheCore() {
        val device = Device(setOf("library.read", "launch"))
        val folder = device.fixture("single/Super_Meat_Boy")
        val result = add(device, PcGameAddRequest(folder.path, client = "droiddeck"))
        assertEquals(PcGameAddResult.Refused(PcGameCodes.PERMISSION_DENIED), result)
        assertTrue(device.calls.isEmpty())
        assertEquals("pc_games.add", PERMISSION_PC_GAMES_ADD)
    }

    /** With the permission, a game is added and the id is the one the library has; asking again says `already_added` with it. */
    @Test
    fun addedThenAlreadyAddedCarryTheGameId() {
        val device = Device(setOf(PERMISSION_PC_GAMES_ADD))
        device.core.setPcStorage("droiddeck", device.storage.path)
        val folder = device.fixture("single/Super_Meat_Boy")
        val first = add(device, PcGameAddRequest(folder.path, title = "  ", client = "droiddeck"))
        val id = (first as PcGameAddResult.Added).gameId
        assertTrue(device.core.games(null).any { it.id == id })
        val again = add(device, PcGameAddRequest(folder.path, client = "droiddeck")) as PcGameAddResult.Refused
        assertEquals(PcGameCodes.ALREADY_ADDED, again.code)
        assertEquals(id, again.gameId)
        assertEquals(null, device.calls.first().title)
    }

    /** Several executables: `ambiguous_executable` with the candidates as plain types; naming one then adds the game. */
    @Test
    fun ambiguousFolderOffersCandidatesAndTheChosenExeAdds() {
        val device = Device(setOf(PERMISSION_PC_GAMES_ADD))
        device.core.setPcStorage("droiddeck", device.storage.path)
        val folder = device.fixture("several/Two Exes")
        val refused = add(device, PcGameAddRequest(folder.path, client = "droiddeck")) as PcGameAddResult.Refused
        assertEquals(PcGameCodes.AMBIGUOUS_EXECUTABLE, refused.code)
        assertEquals(2, refused.candidates.size)
        val core = (device.core.examinePcFolder(folder.path)).executables
        assertEquals(core.map { it.relative }, refused.candidates.map { it.relative })
        assertEquals(core.map { it.bits.toInt() }, refused.candidates.map { it.bits })
        assertTrue(refused.candidates.all { File(it.path).isFile && it.machine.isNotEmpty() })
        val chosen = add(device, PcGameAddRequest(folder.path, exe = refused.candidates.first().path, client = "droiddeck"))
        assertTrue(chosen is PcGameAddResult.Added)
    }

    /** The codes the core refuses with come through unchanged, the ones the Pod can read as constants. */
    @Test
    fun coreCodesPassThroughAndAreTheDocumentedOnes() {
        val device = Device(setOf(PERMISSION_PC_GAMES_ADD))
        val folder = device.fixture("single/Super_Meat_Boy")
        assertEquals(PcGameCodes.CLIENT_MISSING, (add(device, PcGameAddRequest(folder.path)) as PcGameAddResult.Refused).code)
        assertEquals(PcGameCodes.CLIENT_UNSUPPORTED, (add(device, PcGameAddRequest(folder.path, client = "retroarch")) as PcGameAddResult.Refused).code)
        assertEquals(PcGameCodes.STORAGE_NOT_SET, (add(device, PcGameAddRequest(folder.path, client = "droiddeck")) as PcGameAddResult.Refused).code)
        device.core.setPcStorage("droiddeck", device.storage.path)
        val fake = (add(device, PcGameAddRequest(device.fixture("not_pe/Fake Game").path, client = "droiddeck")) as PcGameAddResult.Refused)
        assertEquals(PcGameCodes.NOT_PE, fake.code)
        val none = (add(device, PcGameAddRequest(device.fixture("empty/No Exe").path, client = "droiddeck")) as PcGameAddResult.Refused)
        assertEquals(PcGameCodes.NO_EXECUTABLE, none.code)
        val core = setOf(
            PcGameCodes.NO_EXECUTABLE, PcGameCodes.AMBIGUOUS_EXECUTABLE, PcGameCodes.NOT_PE, PcGameCodes.CLIENT_MISSING,
            PcGameCodes.CLIENT_UNSUPPORTED, PcGameCodes.STORAGE_NOT_SET, PcGameCodes.STORAGE_UNREACHABLE, PcGameCodes.MOVE_FAILED,
            PcGameCodes.ALREADY_ADDED, PcGameCodes.NO_CONTAINER, PcGameCodes.OUTSIDE_DRIVES,
            PcGameCodes.NEEDS_CLIENT_ID, PcGameCodes.BAD_CLIENT_ID,
        )
        val shizuku = setOf(PcGameCodes.SHIZUKU_NOT_INSTALLED, PcGameCodes.SHIZUKU_NOT_RUNNING, PcGameCodes.SHIZUKU_NO_PERMISSION)
        assertEquals("the app has a text for every code of the core and of the placement", core + shizuku, PC_REFUSAL_CODES.toSet())
    }

    /**
     * GameHub Lite through the Pod call: without an id the answer is `needs_client_id` with the exe to pick; the overload with
     * the id adds the game, and the one-argument call is the same as passing no id. The old three-argument `Refused` still builds.
     */
    @Test
    fun clientIdOverloadAsksThenAdds() {
        val device = Device(setOf(PERMISSION_PC_GAMES_ADD))
        val folder = device.fixture("single/Super_Meat_Boy")
        val request = PcGameAddRequest(folder.path, client = "gamehub-lite")
        val asked = add(device, request) as PcGameAddResult.Refused
        assertEquals(PcGameCodes.NEEDS_CLIENT_ID, asked.code)
        assertEquals(File(folder, "Game.exe").path, asked.exe)
        val bad = runBlocking { device.host.addPcGame(request, "a b") } as PcGameAddResult.Refused
        assertEquals(PcGameCodes.BAD_CLIENT_ID, bad.code)
        val added = runBlocking { device.host.addPcGame(request, "abc-1") }
        assertTrue(added is PcGameAddResult.Added)
        assertEquals(listOf<String?>(null, "a b", "abc-1"), device.calls.map { it.clientId })
        assertEquals(PcGameAddResult.Refused("x", emptyList(), null), PcGameAddResult.Refused("x"))
    }

    /** A failure of the core that is not a refusal is `core_error`, not an exception in the Pod. */
    @Test
    fun coreFailureIsACodeNotAnException() {
        val host = AppPodHost(
            podId = "test.pod",
            permissions = setOf(PERMISSION_PC_GAMES_ADD),
            app = null,
            theme = Device(emptySet()).core.activeTheme().toZTheme(1),
            addPc = { throw CoreException.Database() },
        )
        val result = runBlocking { host.addPcGame(PcGameAddRequest("/x")) }
        assertEquals(PcGameAddResult.Refused(PcGameCodes.CORE_ERROR), result)
    }

    /** The request becomes the core's with the same fields; a blank title is no title. */
    @Test
    fun requestMapsFieldByField() {
        assertEquals(PcGameRequest("/a", "/a/b.exe", "T", "droiddeck", null, null), PcGameAddRequest("/a", "/a/b.exe", "T", "droiddeck").toCore())
        assertEquals(PcGameRequest("/a", null, null, null, null, null), PcGameAddRequest("/a", title = " \t").toCore())
        assertEquals(PcGameRequest("/a", null, null, "gamehub-lite", null, "42"), PcGameAddRequest("/a", client = "gamehub-lite").toCore("42"))
    }

    /** Pods of API 4 and API 1 still load and the API 5 one declares the new permission, all through the real reader. */
    @Test
    fun olderApisStillLoadAndApi5CarriesThePermission() {
        val core = Device(emptySet()).core
        val packages = File(fixtures, "pods/packages")
        val v4 = core.inspectPod(File(packages, "valid-api4.zlpod").path)
        assertEquals(4u, v4.api)
        val v1 = core.inspectPod(File(packages, "valid.zlpod").path)
        assertEquals(1u, v1.api)
        val v5 = core.inspectPod(File(packages, "valid-api5-pc-games.zlpod").path)
        assertEquals(5u, v5.api)
        assertEquals(listOf("pc_games.add"), v5.permissions)
        val tooNew = runCatching { core.inspectPod(File(packages, "api-too-new.zlpod").path) }.exceptionOrNull() as CoreException.Pod
        assertEquals(listOf("API_TOO_NEW"), tooNew.issues)
    }
}
