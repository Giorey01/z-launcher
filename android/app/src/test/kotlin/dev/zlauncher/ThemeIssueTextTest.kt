package dev.zlauncher

import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.IssueCode
import dev.zlauncher.core.nativecore.Severity
import dev.zlauncher.core.nativecore.ThemeIssue
import dev.zlauncher.ui.settings.exportName
import dev.zlauncher.ui.settings.issueMessageRes
import dev.zlauncher.ui.settings.issueTextRes
import dev.zlauncher.ui.settings.issueWhere
import dev.zlauncher.ui.settings.themeErrorRes
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** The readable texts of the validator's codes and where they point (RF-49), through the real Rust library. */
class ThemeIssueTextTest {
    /** A ZIP at a temporary path holding the given files. */
    private fun zipOf(vararg files: Pair<String, String>): File {
        val zip = File(Files.createTempDirectory("zl-theme-issues").toFile(), "theme.zip")
        ZipOutputStream(zip.outputStream()).use { out ->
            for ((name, text) in files) {
                out.putNextEntry(ZipEntry(name))
                out.write(text.toByteArray())
                out.closeEntry()
            }
        }
        return zip
    }

    /** A core over an empty data folder. */
    private fun core(): Core = Core(Files.createTempDirectory("zl-theme-core").toFile().path)

    /** A theme with a trailing comma imports, and the report says where the JSON stops being valid. */
    @Test
    fun syntaxErrorKeepsItsLine() {
        val broken = "{\n  \"name\": \"Broken\",\n  \"version\": \"1\",\n}"
        val report = core().importThemeZip(zipOf("Broken/theme.json" to broken).path)
        val issue = report.issues.first { it.code == IssueCode.INVALID_JSON }
        assertEquals(Severity.ERROR, issue.severity)
        assertEquals(4u, issue.line)
        assertTrue(issueWhere(issue).contains("theme.json $"))
        assertTrue(issueWhere(issue).endsWith("(4:${issue.column})"))
    }

    /** Every code of the validator has its own text, and a failed copy is told apart from a JSON error. */
    @Test
    fun everyCodeHasItsText() {
        val texts = IssueCode.entries.map { issueMessageRes(it) }
        assertEquals(texts.size, texts.toSet().size)
        val copy = ThemeIssue("x", Severity.ERROR, IssueCode.INVALID_JSON, "copy_failed", 0u, 0u)
        assertEquals(R.string.issue_copy_failed, issueTextRes(copy))
        assertEquals(R.string.issue_invalid_json, issueTextRes(copy.copy(location = "$")))
    }

    /** A pack's location already names its file, a theme's does not. */
    @Test
    fun locationsNameTheirFile() {
        val pack = ThemeIssue("pk", Severity.WARNING, IssueCode.UNKNOWN_KEY, "metadata.json:$.x", 0u, 0u)
        assertEquals("pk · metadata.json $.x", issueWhere(pack))
        assertEquals("th · theme.json $.a", issueWhere(pack.copy(source = "th", location = "$.a")))
    }

    /** A file that is not a ZIP fails with a code the app turns into a sentence. */
    @Test
    fun importFailureCodesHaveTexts() {
        val notZip = File(Files.createTempDirectory("zl-theme-bad").toFile(), "x.zip").apply { writeText("not a zip") }
        try {
            core().importThemeZip(notZip.path)
            fail("a text file is not a theme")
        } catch (e: CoreException.Theme) {
            assertNotNull(themeErrorRes(e.code))
        }
        assertNull(themeErrorRes("something_new"))
    }

    @Test
    fun exportingTheBuiltInThemeHasAText() {
        val out = File(Files.createTempDirectory("zl-theme-export").toFile(), "out.zip")
        try {
            core().exportThemeZip(out.path)
            fail("the built-in theme has no folder to export")
        } catch (e: CoreException.Theme) {
            assertEquals("builtin_theme", e.code)
            assertNotNull(themeErrorRes(e.code))
        }
    }

    @Test
    fun exportFileNames() {
        assertEquals("wiive-dark.zip", exportName("Wiive  Dark!"))
        assertEquals("città.zip", exportName("Città"))
        assertEquals("theme.zip", exportName("???"))
    }
}
