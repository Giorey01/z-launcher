package dev.zlauncher

import dev.zlauncher.core.nativecore.BackupKind
import dev.zlauncher.core.nativecore.BackupListener
import dev.zlauncher.core.nativecore.BackupPhase
import dev.zlauncher.core.nativecore.BackupPlan
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.RestorePlan
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.core.nativecore.backupIsDue
import dev.zlauncher.core.nativecore.backupsToDelete
import dev.zlauncher.core.nativecore.listBackups
import java.io.File
import java.nio.file.Files
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** Backup and restore (RF-71) through the real Rust library, with the names of `fixtures/backup/names.json`. */
class BackupCoreTest {
    /** The shared fixture. */
    private val doc = JSONObject(File(checkNotNull(System.getProperty("zl.fixturesDir")), "backup/names.json").readText())

    /** A scan that ignores its progress. */
    private object Quiet : ScanListener {
        override fun onEvent(event: ScanEvent) = Unit
    }

    /** A listener that keeps the phases it was told and never stops. */
    private class Phases : BackupListener {
        /** The phases told, in order. */
        val seen = mutableListOf<BackupPhase>()

        override fun onProgress(phase: BackupPhase, done: ULong, total: ULong) {
            if (seen.lastOrNull() != phase) seen += phase
        }

        override fun isCancelled(): Boolean = false
    }

    /** A device: a folder with one GBA game scanned into a core. */
    private class Device {
        /** The folder of everything. */
        val dir: File = Files.createTempDirectory("zl-backup-test").toFile()

        /** The data folder of the core. */
        val data = File(dir, "data")

        /** The core. */
        val core: Core

        init {
            File(dir, "Games/gba").mkdirs()
            File(dir, "Games/gba/Alpha.gba").writeText("x")
            core = Core(data.path)
            core.addRoot(File(dir, "Games").path, null)
            core.scan(Quiet)
        }
    }

    /** The strings of a JSON array. */
    private fun strings(array: org.json.JSONArray): List<String> = List(array.length()) { array.getString(it) }

    /** File names read back give the kind and the time of the fixture; other files are not backups. */
    @Test
    fun namesOfTheFixtureAreRead() {
        val cases = doc.getJSONArray("names")
        val parsed = listBackups(List(cases.length()) { cases.getJSONObject(it).getString("name") })
        assertEquals(cases.length(), parsed.size)
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val found = parsed.single { it.name == case.getString("name") }
            assertEquals(case.getLong("created"), found.created)
            assertEquals(case.getString("kind").uppercase(), found.kind.name)
        }
        assertTrue(listBackups(strings(doc.getJSONArray("not_backups"))).isEmpty())
    }

    /** Thinning and the weekly schedule follow the fixture. */
    @Test
    fun thinningAndScheduleFollowTheFixture() {
        val retention = doc.getJSONObject("retention")
        assertEquals(
            strings(retention.getJSONArray("delete")).sorted(),
            backupsToDelete(strings(retention.getJSONArray("names"))).sorted(),
        )
        assertTrue(backupIsDue(emptyList()))
    }

    /** A backup carries a jingle to a new device, and a damaged one is refused with its code. */
    @Test
    fun backupRestoresOntoAnotherDeviceAndDamageIsRefused() {
        val old = Device()
        File(old.data, "jingles").mkdirs()
        File(old.data, "jingles/start.ogg").writeBytes(byteArrayOf(1, 2, 3))
        val zip = File(old.dir, "out/b.zip")
        val plan = BackupPlan(zip.path, BackupKind.MANUAL, emptyList(), listOf(old.dir.path), "0.2.0")
        val phases = Phases()
        assertTrue(old.core.createBackup(plan, phases).entries >= 2u)
        assertTrue(BackupPhase.FILES in phases.seen)
        assertEquals(BackupKind.MANUAL, old.core.inspectBackup(zip.path).kind)

        val new = Device()
        val restore = RestorePlan(zip.path, File(new.dir, "safety").path, listOf(new.dir.path), "0.2.0")
        val report = new.core.restoreBackup(restore, Phases())
        assertTrue(report.unmapped.isEmpty())
        assertEquals(3, File(new.data, "jingles/start.ogg").readBytes().size)
        assertNotNull(File(new.dir, "safety").listFiles()?.singleOrNull())

        val bytes = zip.readBytes()
        bytes[bytes.size / 2] = (bytes[bytes.size / 2].toInt() xor 0xff).toByte()
        zip.writeBytes(bytes)
        try {
            Device().core.restoreBackup(restore.copy(archive = zip.path), Phases())
            fail("a damaged backup must be refused")
        } catch (e: CoreException.Backup) {
            assertFalse(e.code.isEmpty())
        }
    }
}
