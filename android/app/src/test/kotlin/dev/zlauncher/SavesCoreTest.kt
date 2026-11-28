package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.core.nativecore.ScopeRef
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.saves.AppSaveFiles
import dev.zlauncher.saves.SaveEnvironment
import dev.zlauncher.saves.shizuku.IFileService
import java.io.File
import java.nio.file.Files
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** The saves vault through the real Rust library, with the app's file access over a temporary storage (RF-57..59, RF-81). */
class SavesCoreTest {
    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A device whose storage is [root] and whose Shizuku is [shizuku]; no service is ever reachable in a JVM test. */
    private class Device(private val root: File, var shizuku: ShizukuState = ShizukuState.READY) : SaveEnvironment {
        override fun storageRoot(): String = root.path
        override fun hasAllFiles(): Boolean = true
        override fun androidDataDirect(): Boolean = false
        override fun shizuku(): ShizukuState = shizuku
        override fun shizukuFiles(): IFileService? = null
    }

    /** The shared fixture of the layout, read the same way the Rust test reads it. */
    private fun fixture(): JSONObject = JSONObject(File(System.getProperty("zl.fixturesDir"), "saves/layout.json").readText())

    /** The strings of a JSON array. */
    private fun strings(a: JSONArray): List<String> = (0 until a.length()).map { a.getString(it) }

    /** Writes [files] under [root]. */
    private fun put(root: File, files: List<String>) = files.forEach {
        File(root, it).apply { parentFile.mkdirs() }.writeText(it)
    }

    /** A core over the fixture's device. */
    private fun coreOn(root: File, device: Device): Core {
        val core = Core(File(root.parentFile, "data").path)
        core.setSaveFiles(AppSaveFiles(device))
        core.addRoot(File(root, "Games").path, null)
        core.scan(Quiet)
        return core
    }

    /** Each game of the shared fixture finds exactly the files the Rust test expects, in the same order. */
    @Test
    fun theSharedLayoutGivesEachGameExactlyItsFiles() {
        val fixture = fixture()
        val dir = Files.createTempDirectory("zl-saves-test").toFile()
        val storage = File(dir, "sdcard").apply { mkdirs() }
        put(storage, strings(fixture.getJSONArray("roms")) + strings(fixture.getJSONArray("files")))
        val core = coreOn(storage, Device(storage))
        val packages = strings(fixture.getJSONArray("packages"))
        val cases = fixture.getJSONArray("cases")
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val game = core.games(null).single { it.title == case.getString("game") }
            val saves = core.gameSaves(game.id, packages)
            val scopes = case.getJSONObject("scopes")
            for (location in scopes.keys()) {
                val found = saves.scopes.single { it.scope.location == location }.files.map { it.path }
                assertEquals("${game.title} / $location", strings(scopes.getJSONArray(location)), found)
            }
        }
    }

    /** A snapshot, a ruined save and a restore through the Kotlin file access: the old save is back, a safety copy exists. */
    @Test
    fun aRestoreBringsBackTheOldSaveAfterASafetyCopy() {
        val dir = Files.createTempDirectory("zl-saves-test").toFile()
        val storage = File(dir, "sdcard").apply { mkdirs() }
        put(storage, listOf("Games/gb/Tetris.gb"))
        File(storage, "RetroArch/saves").mkdirs()
        val save = File(storage, "RetroArch/saves/Tetris.srm").apply { writeText("good") }
        val core = coreOn(storage, Device(storage))
        val packages = listOf("com.retroarch.aarch64")
        val game = core.games(null).single().id
        val ref = ScopeRef("retroarch", "saves", game)
        val snap = core.snapshotScope(ref, packages, null)
        assertEquals("CREATED", snap.status)
        save.writeText("ruined")
        val report = core.restoreSnapshot(snap.snapshotId!!, packages)
        assertEquals("good", save.readText())
        assertNotNull(report.safetySnapshot)
        assertFalse(File(storage, "RetroArch/saves").listFiles()!!.any { it.name.endsWith(".zlpart") })
        val versions = core.gameSaves(game, packages).scopes.single { it.scope.location == "saves" }.versions
        assertEquals(listOf("before_restore", "manual"), versions.map { it.reason })
    }

    /** A save under Android/data with Shizuku not running is not reachable: the core says why, and nothing is read. */
    @Test
    fun androidDataIsNotReachableWithoutShizuku() {
        val dir = Files.createTempDirectory("zl-saves-test").toFile()
        val storage = File(dir, "sdcard").apply { mkdirs() }
        put(storage, listOf("Games/gc/Melee.iso", "Android/data/org.dolphinemu.dolphinemu/files/GC/USA/Card A.raw"))
        val device = Device(storage, ShizukuState.NOT_RUNNING)
        val core = coreOn(storage, device)
        val packages = listOf("org.dolphinemu.dolphinemu")
        assertEquals("SHIZUKU_NOT_RUNNING", core.saveEmulators(packages).single().reach)
        val ref = ScopeRef("dolphin", "gc", null)
        val error = assertThrows(CoreException.Saves::class.java) { core.snapshotScope(ref, packages, null) }
        assertEquals("SHIZUKU_NOT_RUNNING", error.code)
        device.shizuku = ShizukuState.NO_PERMISSION
        assertEquals("SHIZUKU_NO_PERMISSION", core.saveEmulators(packages).single().reach)
        assertTrue(core.savesVault(packages).consoles.isEmpty())
    }
}
