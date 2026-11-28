package dev.zlauncher.core

import dev.zlauncher.BuildConfig
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.SaveFiles
import dev.zlauncher.core.nativecore.SecretStore
import java.io.File
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Opens the Rust core once, in the app's private folder, and runs calls on the IO dispatcher. The API keys go to
 * [secrets] (the Keystore), which the core gets before any other call, together with the developer credentials the
 * build was given for ScreenScraper (empty when the maintainer gave none) and the language of the app and, when there is one, the access to the emulators' files (saves vault); keys an older version kept in the database
 * move there then.
 */
class CoreProvider(private val dataDir: File, private val secrets: SecretStore, private val saveFiles: SaveFiles? = null) {
    /** The core; the database is opened on the first use, never on the main thread. */
    private val core: Core by lazy {
        Core(dataDir.absolutePath).also {
            it.setSecretStore(secrets)
            saveFiles?.let(it::setSaveFiles)
            it.setScreenscraperDeveloper(BuildConfig.SS_DEVID, BuildConfig.SS_DEVPASSWORD, BuildConfig.SS_SOFTNAME)
            it.setMetadataLanguage(Locale.getDefault().language)
        }
    }

    /** Runs [block] with the core on [Dispatchers.IO]; core errors propagate as `CoreException`. */
    suspend fun <T> call(block: (Core) -> T): T = withContext(Dispatchers.IO) { block(core) }
}
