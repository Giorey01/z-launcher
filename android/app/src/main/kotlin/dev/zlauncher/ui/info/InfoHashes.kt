package dev.zlauncher.ui.info

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.RomHash
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.PadButton

/** Opacity of the digests' text, a little under the description's. */
private const val DIGEST_ALPHA = 0.75f

/** Focus key of the button that opens and closes the checksums. */
internal const val HASHES_KEY = "info:hashes"

/**
 * The checksums of the game's files (RF-05), folded under one button: "Checksums (n)" opens a compact list with, for
 * each file (or entry of an archive), its CRC32, MD5 and SHA1. Nothing is drawn when the game has no hash yet.
 */
@Composable
internal fun HashSection(hashes: List<RomHash>, memory: FocusMemory) {
    if (hashes.isEmpty()) return
    var open by remember(hashes) { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        val label = stringResource(if (open) R.string.info_hashes_hide else R.string.info_hashes_show, hashes.size)
        PadButton(label, { open = !open }, memory.track(HASHES_KEY))
        if (open) hashes.forEach { HashEntry(it) }
    }
}

/** One file: its name, then its digests, or the reason it could not be hashed. */
@Composable
private fun HashEntry(hash: RomHash) {
    val color = Color.White.copy(alpha = DIGEST_ALPHA)
    Column(Modifier.fillMaxWidth()) {
        Text(hashName(hash), color = Color.White, fontSize = 13.sp, maxLines = 2)
        val failure = hash.error
        if (failure != null) {
            Text(stringResource(hashErrorRes(failure)), color = color, fontSize = 12.sp)
            return
        }
        digestLines(hash).forEach { (name, value) ->
            Text("$name  $value", color = color, fontSize = 11.sp, fontFamily = FontFamily.Monospace)
        }
    }
}

/** The name to show: the file's name, then the entry inside the archive when there is one. */
internal fun hashName(hash: RomHash): String {
    val file = hash.filePath.substringAfterLast('/')
    return if (hash.entry.isEmpty()) file else file + " > " + hash.entry
}

/** The digests that exist, as (name, value) pairs in the order CRC32, MD5, SHA1. */
internal fun digestLines(hash: RomHash): List<Pair<String, String>> =
    listOfNotNull(
        hash.crc32?.let { "CRC32" to it },
        hash.md5?.let { "MD5" to it },
        hash.sha1?.let { "SHA1" to it },
    )

/** The text that explains the lasting failure code of a file. */
private fun hashErrorRes(code: String): Int = when (code) {
    "too_large" -> R.string.info_hash_err_too_large
    "password" -> R.string.info_hash_err_password
    "damaged" -> R.string.info_hash_err_damaged
    "unsupported" -> R.string.info_hash_err_unsupported
    "empty" -> R.string.info_hash_err_empty
    else -> R.string.info_hash_err_other
}
