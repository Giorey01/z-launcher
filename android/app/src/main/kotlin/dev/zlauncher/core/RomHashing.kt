package dev.zlauncher.core

import dev.zlauncher.ZLauncherApp
import dev.zlauncher.core.nativecore.HashEvent
import dev.zlauncher.core.nativecore.HashListener
import dev.zlauncher.core.nativecore.MetaTrigger
import dev.zlauncher.ui.settings.ArtDownload
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/**
 * The checksums (CRC32, MD5, SHA1) of the ROM files, computed in the background by the core: after every scan the
 * files that are new or changed are read once, zip and 7z entries included, and CHD images are identified from
 * their header. The core runs the work on a thread of its own and ignores the call when a run is already going, so
 * calling this after each scan is cheap; with nothing to do it ends at once.
 *
 * When a run ends, the core's metadata run for that trigger uses the checksums to fill the empty game info (name, year,
 * developer, publisher, genre) from the libretro-database catalogue, if that source is on and the connection allows the
 * download; the core remembers what it already asked, so that step is cheap too.
 */
object RomHashing {
    /** Starts the hashing of what the last scan left without checksums. */
    fun afterScan(app: ZLauncherApp) {
        CoroutineScope(Dispatchers.IO).launch {
            runCatching { app.core.call { it.startHashing(listener(app)) } }
        }
    }

    /** A listener that fills the game info from libretro-database once a hashing run is over. */
    fun listener(app: ZLauncherApp): HashListener = object : HashListener {
        override fun onEvent(event: HashEvent) {
            if (event is HashEvent.Finished) fillInfo(app)
        }
    }

    /** Fills the empty game info of the library from the checksum catalogue, off the main thread; errors are ignored. */
    fun fillInfo(app: ZLauncherApp) {
        CoroutineScope(Dispatchers.IO).launch {
            val unmetered = Connection.unmetered(app)
            runCatching { app.core.call { it.runMetadata(MetaTrigger.AfterHashing, unmetered, ArtDownload()) } }
        }
    }
}
