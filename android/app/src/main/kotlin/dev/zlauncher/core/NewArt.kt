package dev.zlauncher.core

import dev.zlauncher.ZLauncherApp
import dev.zlauncher.core.nativecore.MetaTrigger
import dev.zlauncher.ui.settings.ArtDownload
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The metadata of the games a scan or an import added: the core's run for that trigger fills, in the background and only
 * where a field is empty, their cover, hero and logo from SteamGridDB (with the user's key), the description, dates and
 * art of the Steam ones from the public store, and their HowLongToBeat times, each source at its own pace and only when
 * the connection allows it. Only the games added since the given time are looked up (the core keeps when each game was
 * added), and a game a source does not know is remembered, so it is not asked again at every scan.
 */
object NewArt {
    /** Now, in the Unix seconds the core keeps the time a game was added in: take it before the scan. */
    fun now(): Long = System.currentTimeMillis() / MILLIS_PER_SECOND

    /** After a scan started at [since] that added [added] games; [changed] runs on the main thread when art arrived. */
    fun afterScan(app: ZLauncherApp, since: Long, added: UInt, changed: () -> Unit = {}) {
        if (added == 0u) return
        CoroutineScope(Dispatchers.IO).launch {
            val unmetered = Connection.unmetered(app)
            val report = runCatching {
                app.core.call { it.runMetadata(MetaTrigger.AfterScan(since), unmetered, ArtDownload()) }
            }.getOrNull()
            if ((report?.sources?.sumOf { it.filled.toLong() } ?: 0L) > 0L) withContext(Dispatchers.Main) { changed() }
        }
    }

    /** Milliseconds in a second. */
    private const val MILLIS_PER_SECOND = 1000L
}
