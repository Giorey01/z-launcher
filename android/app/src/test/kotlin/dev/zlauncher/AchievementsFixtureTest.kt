package dev.zlauncher

import dev.zlauncher.core.nativecore.NewUnlock
import dev.zlauncher.core.nativecore.raHashOfFile
import dev.zlauncher.core.nativecore.raPlatforms
import dev.zlauncher.pods.builtin.hasAchievements
import dev.zlauncher.pods.builtin.percentOf
import dev.zlauncher.pods.builtin.steamLanguage
import dev.zlauncher.pods.builtin.unlockToast
import java.io.File
import java.nio.file.Files
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The achievements contract: `fixtures/achievements/hashes.json` is read here, through the real Rust library, and must
 * give the same hashes the Rust test of `zl-achievements` asserts; plus the words of the notices and the platform rule.
 */
class AchievementsFixtureTest {
    /** The ROM of a case, as the recipe in the fixture says. */
    private fun romOf(case: JSONObject): ByteArray {
        val prefix = case.getString("prefix_hex")
        val rom = ArrayList<Byte>()
        for (i in 0 until prefix.length / 2) rom += prefix.substring(i * 2, i * 2 + 2).toInt(16).toByte()
        val seed = case.getInt("seed")
        for (i in 0 until case.getInt("body_size")) rom += ((i * 131 + (i shr 8) * 17 + seed) and 0xFF).toByte()
        val bytes = rom.toByteArray()
        if (case.getString("transform") == "v64") {
            for (i in 0 until bytes.size - 1 step 2) bytes[i] = bytes[i + 1].also { bytes[i + 1] = bytes[i] }
        }
        return bytes
    }

    @Test
    fun everyFixtureRomHashesLikeTheRustTestSaysThroughTheFfi() {
        val dir = checkNotNull(System.getProperty("zl.fixturesDir"))
        val cases = JSONObject(File(dir, "achievements/hashes.json").readText()).getJSONArray("cases")
        val tmp = Files.createTempDirectory("zl-ach").toFile()
        for (i in 0 until cases.length()) {
            val case = cases.getJSONObject(i)
            val file = File(tmp, "rom$i.bin").also { it.writeBytes(romOf(case)) }
            assertEquals(case.getString("name"), case.getString("expect"), raHashOfFile(case.getString("platform"), file.path))
        }
        assertNull(raHashOfFile("steam", File(tmp, "rom0.bin").path))
    }

    @Test
    fun platformsWithAConsoleAndSteamHaveAchievements() {
        val platforms = raPlatforms().toSet()
        assertTrue(hasAchievements("snes", platforms))
        assertTrue(hasAchievements("steam", platforms))
        assertFalse(hasAchievements("switch", platforms))
    }

    @Test
    fun noticesNameWhatWasWon() {
        val one = { title: String, points: Int -> "$title/$points" }
        val many = { count: Int, titles: String -> "$count:$titles" }
        assertNull(unlockToast(emptyList(), 3, one, many))
        assertEquals("A/5", unlockToast(listOf(NewUnlock("A", 5u)), 3, one, many))
        val four = listOf("A", "B", "C", "D").map { NewUnlock(it, 1u) }
        assertEquals("4:A, B, C…", unlockToast(four, 3, one, many))
        assertEquals("2:A, B", unlockToast(four.take(2), 3, one, many))
    }

    @Test
    fun languageAndPercentRules() {
        assertEquals("italian", steamLanguage("it"))
        assertEquals("english", steamLanguage("de"))
        assertEquals(0, percentOf(0, 0))
        assertEquals(30, percentOf(12, 40))
    }
}
