package dev.zlauncher.ui.hero

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import coil.compose.AsyncImage
import coil.request.ImageRequest
import dev.zlauncher.ZLauncherApp

/** Folder of the app's assets with one picture of each console, `<platform id>.webp` (sources in NOTICE). */
internal const val CONSOLES_ASSET_DIR = "consoles"

/** Platforms and folders that show the picture of another name: the PC ones share a handheld PC (`pc.webp`). */
private val SHARED_PICTURES = mapOf("windows" to "pc", "steam" to "pc", "pcgames" to "pc")

/** Extension of the console pictures. */
private const val CONSOLE_PICTURE_EXT = ".webp"

/**
 * The picture of the console of platform [id] among the [available] file names of the assets folder, as a URI the
 * image loader opens; `null` when the launcher has none (PC folders, engines, platforms without a picture).
 */
internal fun consolePreviewUri(id: String, available: Set<String>): String? {
    val key = id.lowercase()
    val name = (SHARED_PICTURES[key] ?: key) + CONSOLE_PICTURE_EXT
    return if (name in available) "file:///android_asset/$CONSOLES_ASSET_DIR/$name" else null
}

/** The file names in the console pictures folder, read once per process. */
private fun consolePictures(context: Context): Set<String> = cached ?: synchronized(lock) {
    cached ?: (context.assets.list(CONSOLES_ASSET_DIR)?.toSet() ?: emptySet()).also { cached = it }
}

/** Cache of [consolePictures]. */
@Volatile private var cached: Set<String>? = null

/** Lock of [cached]. */
private val lock = Any()

/** The console picture of platform [id] ([consolePreviewUri]). */
@Composable
internal fun rememberConsolePreview(id: String): String? {
    val context = LocalContext.current
    return remember(id) { consolePreviewUri(id, consolePictures(context)) }
}

/** The year platform [id] came out, from the core's platform data; `null` while loading or when unknown. */
@Composable
internal fun rememberReleased(id: String): Int? {
    val app = LocalContext.current.applicationContext as ZLauncherApp
    return produceState<Int?>(null, id) { value = app.core.call { it.platformReleased(id) }?.toInt() }.value
}

/** A console picture from the app's assets. */
@Composable
internal fun ConsolePicture(uri: String, modifier: Modifier) {
    val context = LocalContext.current
    val request = remember(uri) { ImageRequest.Builder(context).data(uri).crossfade(false).build() }
    AsyncImage(request, null, modifier, contentScale = ContentScale.Fit)
}
