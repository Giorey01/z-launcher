package dev.zlauncher

import dev.zlauncher.pcgames.PC_REFUSAL_CODES
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The texts of the PC games screens exist in both languages with the same placeholders (the core only sends codes). */
class PcStringsTest {
    /** The strings of a `strings.xml` as name to text. */
    private fun strings(folder: String): Map<String, String> {
        val xml = File("src/main/res/$folder/strings.xml").readText()
        return Regex("""<string name="([a-z0-9_]+)">(.*?)</string>""", RegexOption.DOT_MATCHES_ALL)
            .findAll(xml).associate { it.groupValues[1] to it.groupValues[2] }
    }

    /** The names that belong to the PC games feature. */
    private fun Map<String, String>.pc() = filterKeys { it.startsWith("pc_") || it.startsWith("msg_pc_") || it.startsWith("st_pc") }

    /** The placeholders (`%1$s`, `%2$d`) of a text, in order. */
    private fun placeholders(text: String) = Regex("""%\d\$[sd]""").findAll(text).map { it.value }.toList()

    /** Every name is in English and in Italian, and the two texts take the same values. */
    @Test
    fun bothLanguagesHaveTheSameStrings() {
        val en = strings("values").pc()
        val ita = strings("values-it").pc()
        assertTrue("there are PC strings", en.size > 40)
        assertEquals(en.keys, ita.keys)
        for ((name, text) in en) {
            assertEquals(name, placeholders(text).sorted(), placeholders(ita.getValue(name)).sorted())
        }
    }

    /** Each refusal code of the core has a message string named after it. */
    @Test
    fun everyRefusalCodeHasItsMessageInBothLanguages() {
        for (folder in listOf("values", "values-it")) {
            val names = strings(folder).keys
            for (code in PC_REFUSAL_CODES) assertTrue("$folder msg_pc_$code", "msg_pc_$code" in names)
        }
    }
}
