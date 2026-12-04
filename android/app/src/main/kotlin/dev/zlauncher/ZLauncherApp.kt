package dev.zlauncher

import android.app.Application
import android.os.Build
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import coil.ImageLoader
import coil.ImageLoaderFactory
import coil.decode.GifDecoder
import coil.decode.ImageDecoderDecoder
import dev.zlauncher.apps.InstalledApps
import dev.zlauncher.apps.RecentApps
import dev.zlauncher.audio.DefaultMusic
import dev.zlauncher.backup.BackupManager
import dev.zlauncher.audio.JinglePlayer
import dev.zlauncher.audio.MusicPlayer
import dev.zlauncher.audio.SoundLatency
import dev.zlauncher.audio.MusicVisibility
import dev.zlauncher.audio.SoundFx
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.KeystoreSecrets
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.perf.PerfController
import dev.zlauncher.perf.createPerfController
import dev.zlauncher.ui.art.ArtResolver
import dev.zlauncher.ui.theme.ThemeStore
import dev.zlauncher.pcgames.PlacementEnvironment
import dev.zlauncher.pcgames.ShizukuPlacementEnvironment
import dev.zlauncher.pods.PodLoader
import dev.zlauncher.pods.PodRegistry
import dev.zlauncher.pods.builtin.BuiltinServices
import dev.zlauncher.saves.AppSaveFiles
import dev.zlauncher.saves.SystemSaveEnvironment
import dev.zlauncher.saves.shizuku.ShizukuClient
import dev.zlauncher.sessions.SessionTracker
import dev.zlauncher.storage.Storage
import java.io.File
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking

/**
 * The application: owns the objects every screen on every display shares (the Rust core, the installed-app
 * list, the theme, the art resolver, the sounds) and the view-model store, so the launcher's state
 * outlives its activities and is the same on both displays.
 */
class ZLauncherApp : Application(), ImageLoaderFactory, ViewModelStoreOwner, BuiltinServices {
    /** The Rust core, opened lazily on the first call. */
    override lateinit var core: CoreProvider
        private set

    /** The optional Shizuku connection of the saves vault. */
    lateinit var shizuku: ShizukuClient
        private set

    /** The sampling of the performance Pod (RF-91, RF-93): started and stopped around a game session. */
    override lateinit var perf: PerfController
        private set

    /** The privileged file work that puts a PC game into a client's folder under `Android/data` (`docs/spec/pc-games.md` §3.6). */
    lateinit var pcPlacement: PlacementEnvironment
        private set

    /** Launcher activities installed on the device and their icons. */
    lateinit var apps: InstalledApps
        private set

    /** The apps launched last. */
    lateinit var recent: RecentApps
        private set

    /** Answers about theme art, cached per theme. */
    lateinit var art: ArtResolver
        private set

    /** The interface sounds. */
    lateinit var sound: SoundFx
        private set

    /** The background music of the theme, playing while a launcher screen is visible. */
    lateinit var music: MusicPlayer

    /** The jingle of the game whose page is open (RF-52). */
    val jingle = JinglePlayer()

    /** The resolved theme shared by all screens. */
    lateinit var themeStore: ThemeStore
        private set

    /** Play sessions from the system's usage events. */
    lateinit var sessions: SessionTracker
        private set

    /** The Pods this build adds (none in the open-source build). */
    lateinit var pods: PodRegistry
        private set

    /** The store of the process-wide view models. */
    override val viewModelStore: ViewModelStore = ViewModelStore()

    /** Creates the shared objects. */
    override fun onCreate() {
        super.onCreate()
        shizuku = ShizukuClient(this)
        pcPlacement = ShizukuPlacementEnvironment(shizuku)
        core = CoreProvider(filesDir, KeystoreSecrets(this), AppSaveFiles(SystemSaveEnvironment(Storage::hasAllFilesAccess, shizuku)))
        perf = createPerfController(this, core, shizuku)
        apps = InstalledApps(packageManager)
        recent = RecentApps(this)
        art = ArtResolver(core)
        sound = SoundFx()
        SoundLatency.install(this)
        DefaultMusic.install(this, filesDir)
        music = MusicPlayer(this)
        registerActivityLifecycleCallbacks(MusicVisibility(music))
        themeStore = ThemeStore(core, art, sound, music)
        sessions = SessionTracker(this, core)
        val activePodFile = File(filesDir, "active_pod")
        if (activePodFile.exists()) {
            val crashedScreenPodId = runCatching { activePodFile.readText().trim() }.getOrDefault("")
            activePodFile.delete()
            if (crashedScreenPodId.isNotEmpty()) {
                CoroutineScope(Dispatchers.IO).launch {
                    android.util.Log.w(POD_HEALTH_TAG, "Crash of Pod $crashedScreenPodId: process died while it was on screen")
                core.call { it.recordPodCrash(crashedScreenPodId, "Process died while Pod screen was open") }
                }
            }
        }
        reloadPods()
        CoroutineScope(Dispatchers.IO).launch { BackupManager(this@ZLauncherApp, core).runIfDue() }
    }

    /** Reloads the Pod registry with active installed external pods (if enabled) and built-ins. */
    fun reloadPods() {
        val loader = PodLoader(this, File(filesDir, "pods"))
        val onCrash: (String, String) -> Unit = { id, reason ->
            android.util.Log.w(POD_HEALTH_TAG, "Crash of Pod $id: $reason")
            CoroutineScope(Dispatchers.IO).launch {
                core.call { it.recordPodCrash(id, reason) }
            }
        }
        val activePods = runBlocking(Dispatchers.IO) {
            runCatching {
                if (core.call { it.externalPodsEnabled() }) {
                    core.call { it.listActivePods() }
                } else {
                    emptyList()
                }
            }.getOrDefault(emptyList())
        }
        val loadResult = loader.loadExternalPods(activePods, onCrash)
        pods = PodRegistry.load(classLoader, loadResult.externalPods, onCrash) { it.slots(this) }
    }

    override suspend fun installedPackages(): List<String> = apps.list().map { it.packageName }

    override fun requestShizukuPermission(then: () -> Unit) = shizuku.requestPermission { then() }

    override fun shizukuState(): ShizukuState = shizuku.state()

    /** The image loader of the whole app: decodes animated GIF and WebP too. */
    override fun newImageLoader(): ImageLoader = ImageLoader.Builder(this)
        .components { add(if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) ImageDecoderDecoder.Factory() else GifDecoder.Factory()) }
        .build()
}

/** Log tag of the crashes held against the Pods (§10): their reasons are stored, and only the log shows them. */
private const val POD_HEALTH_TAG = "PodHealth"
