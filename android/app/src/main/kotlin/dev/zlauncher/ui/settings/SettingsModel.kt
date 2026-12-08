package dev.zlauncher.ui.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.RomHashing
import dev.zlauncher.core.nativecore.AssetCategory
import dev.zlauncher.core.nativecore.CocoonDataDir
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.FolderKind
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.HashRun
import dev.zlauncher.core.nativecore.HashStatus
import dev.zlauncher.core.nativecore.InstalledPack
import dev.zlauncher.core.nativecore.PartChoice
import dev.zlauncher.core.nativecore.InstalledTheme
import dev.zlauncher.core.nativecore.LibraryMode
import dev.zlauncher.core.nativecore.MetaConfig
import dev.zlauncher.core.nativecore.ScreenScraperState
import dev.zlauncher.core.nativecore.MetaReport
import dev.zlauncher.core.nativecore.MetaSource
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.core.nativecore.PlatformEmulatorSetting
import dev.zlauncher.core.nativecore.RomRoot
import dev.zlauncher.core.nativecore.SteamAccount
import dev.zlauncher.core.nativecore.UnmatchedGame
import dev.zlauncher.core.nativecore.homeFolderKinds
import dev.zlauncher.emulators.EmulatorUpdates
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** The categories of the left rail matching Cocoon. */
enum class Category {
    /** Look: theme, accent, cursor, surface, sounds. */
    PERSONALIZATION,

    /** Folders, emulators, media. */
    LIBRARY,

    /** Accounts, RetroAchievements, Discord. */
    INTEGRATIONS,

    /** Screens and setup. */
    SYSTEM,

    /** Version and credits. */
    ABOUT,
}

/** A list of rows: the root of a category or a subpage. */
sealed interface Page {
    /** The root list of the selected category. */
    data object Root : Page

    /** The installed themes and the import actions. */
    data object Themes : Page

    /** The metadata sources: order, switches, mode and the download rule. */
    data object Metadata : Page

    /** The fields the Chosen fields mode replaces. */
    data object MetaFields : Page

    /** The games one metadata source did not find, by console. */
    data class Unmatched(
        /** The source. */
        val source: MetaSource,
    ) : Page

    /** The layers that can have their own pack. */
    data object PackLayers : Page

    /** The packs of one layer. */
    data class Packs(
        /** The layer. */
        val category: AssetCategory,
    ) : Page

    /** The ROM folders. */
    data object Roots : Page

    /** The default emulator of each platform. */
    data object Emulators : Page

    /** Backup and restore of the whole configuration (RF-71). */
    data object Backup : Page

    /** Windows games from an exe: the client, its games folder, copy or move (RF-94). */
    data object PcGames : Page

    /** Games that disappeared from disk (RF-03). */
    data object MissingGames : Page

    /** The emulators with their installed and latest versions (RF-12). */
    data object EmulatorUpdates : Page

    /** The problems the validator found in a theme, a pack or an import (RF-49), under [title]. */
    data class ThemeIssues(
        /** Name of the theme or pack the list is about. */
        val title: String,
    ) : Page

    /** Glass options (blur, refraction, rim highlight, etc.). */
    data object GlassOptions : Page

    /** Background wallpaper options. */
    data object Wallpapers : Page

    /** Home grid paging and row layout. */
    data object Grid : Page

    /** Tile roundness, scale, and hover scale. */
    data object AppIconStyle : Page

    /** Hero background display, gradients, and logo scales. */
    data object HeroSettings : Page

    /** Dock icon shape and styling. */
    data object DockStyle : Page

    /** UI sound effects and volumes. */
    data object SoundSettings : Page

    /** Background music and jingles. */
    data object JinglesSettings : Page

    /** UI animation speed. */
    data object Animation : Page

    /** The overlays shown during a game: the switches, their order and the permission. */
    data object Overlay : Page

    /** Which Smart Folders the Home shows, one switch each. */
    data object HomeFolders : Page

    /** One row per console of the Home; A scans that console alone. */
    data object RescanConsoles : Page

    /** The Performance Pod: how often a game is measured and how much its overlay shows (RF-91, RF-93). */
    data object Perf : Page

    /** The button remapping of the controller used last (RF-38). */
    data object Remap : Page

    /** The widgets of the Home grid (RF-64). */
    data object HomeWidgets : Page

    /** Now playing dimming and saturation. */
    data object NowPlaying : Page
}

/** What the lists read from the core; loaded when a page opens. */
data class SettingsData(
    /** Installed themes. */
    val themes: List<InstalledTheme> = emptyList(),
    /** Installed packs of all layers. */
    val packs: List<InstalledPack> = emptyList(),
    /** The pack chosen for each image of the smart folders (icon, logo, hero). */
    val smartFolderParts: List<PartChoice> = emptyList(),
    /** Cocoon data folders found on the device. */
    val cocoon: List<CocoonDataDir> = emptyList(),
    /** ROM folders. */
    val roots: List<RomRoot> = emptyList(),
    /** Platforms with their emulator candidates. */
    val emulators: List<PlatformEmulatorSetting> = emptyList(),
    /** The library mode. */
    val libraryMode: LibraryMode = LibraryMode.SMART,
    /** Whether a SteamGridDB key is stored. */
    val hasSgdbKey: Boolean = false,
    /** The Steam account (Web API key set, profile as typed). */
    val steam: SteamAccount = SteamAccount(false, null),
    /** The installed clients that can run a Windows game from an exe, with their games folder. */
    val pcClients: List<PcClient> = emptyList(),
    /** The client games that are not from Steam go to, `null` when none is set. */
    val pcDefaultClient: String? = null,
    /** Adding a PC game copies its folder instead of moving it. */
    val pcCopy: Boolean = false,
    /** The metadata choices, `null` until read. */
    val meta: MetaConfig? = null,
    /** The games the source of the open [Page.Unmatched] page did not find; empty on any other page. */
    val unmatched: List<UnmatchedGame> = emptyList(),
    /** Whether ScreenScraper can be used in this build, and the stored account's name. */
    val screenScraper: ScreenScraperState = ScreenScraperState(false, null),
    /** Games a scan no longer found, by console. */
    val missingGames: List<GameEntry> = emptyList(),
    /** How many validator problems each installed theme or pack has, by id; those without are left out. */
    val themeIssueCounts: Map<String, Int> = emptyMap(),
    /** Milliseconds between two measures of the Performance Pod. */
    val perfIntervalMs: Int = 0,
    /** The detail level of the performance overlay. */
    val perfLevel: Int = 0,
    /** Each Smart Folder the user can switch off, in Home order, and whether the Home shows it. */
    val homeFolders: List<Pair<FolderKind, Boolean>> = emptyList(),
    /** The order the user chose for every folder, `null` while they chose none (by title). */
    val defaultSort: dev.zlauncher.core.nativecore.SortOrder? = null,
    /** The console folders of the Home, for the scan of one console. */
    val consoles: List<dev.zlauncher.core.nativecore.PlatformEntry> = emptyList(),
)

/**
 * The state of the settings screens: which category and page, which row has the cursor, the open dropdown, the
 * data read from the core and the last result message. It is driven by [SettingsKeys] so the same state can be
 * drawn on the big display while the buttons come from the other one.
 */
class SettingsModel(private val app: AppViewModel) {
    /** The selected category. */
    var category by mutableStateOf(Category.PERSONALIZATION)
        private set

    /** Pages above the root of the category. */
    val pages = mutableStateListOf<Page>()

    /** The row with the cursor on the current page. */
    var row by mutableIntStateOf(0)

    /** The cursor is on the category rail, not in the list. */
    var inRail by mutableStateOf(false)

    /** Index of the open dropdown's highlighted option, `-1` when no dropdown is open. */
    var dropdown by mutableIntStateOf(-1)

    /** Data from the core. */
    var data by mutableStateOf(SettingsData())
        private set

    /** The last result (import counts, scan result), shown as the subtitle of the row that produced it. */
    var result by mutableStateOf<UiMessage?>(null)

    /** Id of the row that produced [result]. */
    var resultRow by mutableStateOf<String?>(null)

    /** A long operation is running. */
    var busy by mutableStateOf(false)

    /** Id of the row whose long operation is running, `null` when none. */
    var resultRowRunning by mutableStateOf<String?>(null)
        private set

    /** Set to ask the screen to open the ZIP picker. */
    var wantZip by mutableStateOf(false)

    /** The file name to offer when the screen asks where to save the theme ZIP; `null` when no export is asked. */
    var wantExport by mutableStateOf<String?>(null)

    /** The screen whose wallpaper the picker is asked to choose, `null` when none is asked. */
    var wantWallpaper by mutableStateOf<dev.zlauncher.core.nativecore.WallpaperDisplay?>(null)

    /** Set to ask the screen to open the ROM folder picker. */
    var wantFolder by mutableStateOf(false)

    /** Set while the SteamGridDB key editor is open. */
    var wantSgdbKey by mutableStateOf(false)

    /** The PC client whose container number is being typed, `null` when no such editor is open. */
    var pcContainerFor by mutableStateOf<PcClient?>(null)

    /** Set while the Steam account editor is open. */
    var wantSteamAccount by mutableStateOf(false)

    /** Set while the ScreenScraper account editor is open. */
    var wantScreenScraper by mutableStateOf(false)

    /** The emulator manager: versions, checks, downloads (RF-12). */
    val updates = EmulatorUpdates(app)

    /** The backup page's state (RF-71). */
    val backup = BackupModel(app)

    /** Whether one of the editors (dialogs) is open or a backup job runs; the settings keys stay with it then. */
    val editing: Boolean
        get() = wantSgdbKey || wantSteamAccount || wantScreenScraper || pcContainerFor != null || updates.dialog != null ||
            backup.dialog != null || backup.running

    /** Closes the open editor (B); `false` when none is open, so the screen goes back. */
    fun closeEditor(): Boolean {
        val open = editing
        updates.close()
        backup.dismiss()
        wantSgdbKey = false
        wantSteamAccount = false
        wantScreenScraper = false
        pcContainerFor = null
        return open
    }

    /** The validator problems of the last import and of the theme being looked at (RF-49). */
    val problems = ThemeProblems()

    /** The result of the last metadata run, for the per-source lines; `null` before the first. */
    var metaReport by mutableStateOf<MetaReport?>(null)

    /** The art download running now, `null` when none. */
    var artDownload by mutableStateOf<ArtDownload?>(null)

    /** The state of the background hashing of the ROM files, `null` until read. */
    var hashStatus by mutableStateOf<HashStatus?>(null)
        private set

    /** The coroutine that reads [hashStatus] again while a run is going. */
    private var hashPoll: Job? = null

    /** Cursor row remembered per page, to come back to the same row. */
    private val rowMemory = HashMap<Any, Int>()

    /** The page being shown. */
    val page: Page get() = pages.lastOrNull() ?: Page.Root

    /** Opens the settings at the first category. */
    fun reset() {
        category = Category.PERSONALIZATION
        pages.clear()
        row = 0
        inRail = false
        dropdown = -1
        result = null
        resultRow = null
        reload()
        refreshHash()
        updates.load()
    }

    /** Selects a category (the rail) and shows its root list. */
    fun select(next: Category) {
        category = next
        pages.clear()
        row = 0
        dropdown = -1
        result = null
    }

    /** Steps through the categories by [delta], wrapping around. */
    fun step(delta: Int) {
        val all = Category.entries
        select(all[(category.ordinal + delta).mod(all.size)])
    }

    /** Opens a subpage. */
    fun push(next: Page) {
        rowMemory[pageKey()] = row
        pages.add(next)
        row = 0
        reload()
    }

    /** Goes back one page; `false` when the root is showing (the caller leaves the settings). */
    fun pop(): Boolean {
        if (dropdown >= 0) {
            dropdown = -1
            return true
        }
        val popped = pages.isNotEmpty()
        if (popped) {
            pages.removeAt(pages.lastIndex)
            row = rowMemory[pageKey()] ?: 0
            reload()
        }
        return popped
    }

    /** Key of the current page in [rowMemory]. */
    private fun pageKey(): Any = category to page

    /** Reads the hashing status, and again every second while a run is going. */
    fun refreshHash() {
        if (hashPoll?.isActive == true) return
        hashPoll = app.viewModelScope.launch {
            do {
                val status = try {
                    app.zl.core.call { it.hashStatus() }
                } catch (e: CoreException) {
                    app.message = e.toMessage()
                    null
                }
                hashStatus = status
                val going = status != null && status.run != HashRun.IDLE
                if (going) delay(HASH_POLL_MS)
            } while (going)
        }
    }

    /** Starts the hashing of the files that have no checksums, or asks the run that is going to stop. */
    fun toggleHashing() {
        app.viewModelScope.launch {
            try {
                val running = hashStatus?.run?.let { it != HashRun.IDLE } ?: false
                app.zl.core.call { if (running) it.stopHashing() else it.startHashing(RomHashing.listener(app.zl)) }
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
            refreshHash()
        }
    }

    /** Reads the data the lists need from the core again. */
    fun reload() {
        val open = page
        if (open == Page.Backup) backup.refresh()
        app.viewModelScope.launch {
            try {
                val packages = app.zl.apps.list().map { it.packageName }
                data = app.zl.core.call { core ->
                    SettingsData(
                        themes = core.installedThemes(),
                        packs = core.installedPacks(),
                        smartFolderParts = core.smartFolderParts(),
                        cocoon = core.detectCocoonDataDirs(),
                        roots = core.roots(),
                        emulators = core.platformEmulators(packages),
                        libraryMode = core.libraryMode(),
                        pcClients = core.pcClients(packages),
                        pcDefaultClient = core.pcDefaultClient(),
                        pcCopy = core.pcCopyInsteadOfMove(),
                        hasSgdbKey = core.hasSteamgriddbKey(),
                        steam = core.steamAccount(),
                        meta = core.metadataConfig(),
                        screenScraper = core.screenscraperState(),
                        unmatched = (open as? Page.Unmatched)?.let { core.unmatchedGames(it.source) }.orEmpty(),
                        missingGames = core.missingGames(),
                        themeIssueCounts = issueCounts(core),
                        perfIntervalMs = core.perfIntervalMs().toInt(),
                        perfLevel = core.perfLevel().toInt(),
                        homeFolders = homeFolderKinds().map { it to core.homeFolderShown(it) },
                        defaultSort = core.sortOverride(null),
                        consoles = core.platforms().filter { it.kind == FolderKind.PLATFORM },
                    )
                }
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** The validator problems of each installed theme and pack, counted by id. */
    private fun issueCounts(core: dev.zlauncher.core.nativecore.Core): Map<String, Int> {
        val ids = core.installedThemes().map { it.id } + core.installedPacks().map { it.id }
        return ids.associateWith { core.themeIssues(it).size }.filterValues { it > 0 }
    }

    /** Runs a change in the core, then reloads the theme and the lists. [block] runs off the main thread. */
    fun change(block: (dev.zlauncher.core.nativecore.Core) -> Unit) = change(refreshHome = false, block)

    /** Like [change]; with [refreshHome] the Home reloads its folders once the change is saved. */
    fun change(refreshHome: Boolean, block: (dev.zlauncher.core.nativecore.Core) -> Unit) {
        app.viewModelScope.launch {
            try {
                app.zl.core.call(block)
                app.reloadTheme()
                if (refreshHome) app.refresh()
                reload()
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
        }
    }

    /** Imports the theme ZIP the user picked: copies it to the cache (the core reads paths) and reports the counts. */
    fun importZip(uri: android.net.Uri) {
        work("zip") {
            val file = java.io.File(app.zl.cacheDir, "import.zip")
            app.zl.contentResolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } }
            val report = app.zl.core.call { it.importThemeZip(file.absolutePath) }
            file.delete()
            importMessage(report)
        }
    }

    /**
     * Writes the theme in use, its packs and the choices per part to the file the user picked at [uri]: the core writes
     * a ZIP in the cache (it works on paths), which is then copied there.
     */
    fun exportZip(uri: android.net.Uri) {
        work("export") {
            val file = java.io.File(app.zl.cacheDir, "export.zip")
            try {
                val count = app.zl.core.call { it.exportThemeZip(file.absolutePath) }
                app.zl.contentResolver.openOutputStream(uri, "wt")?.use { out -> file.inputStream().use { it.copyTo(out) } }
                UiMessage(dev.zlauncher.R.string.st_export_done, listOf(count.toString()))
            } finally {
                file.delete()
            }
        }
    }

    /**
     * Gives [display] the picture at [uri] as the user's own wallpaper (copied to the cache under its own extension,
     * which the core checks), or with `null` goes back to the theme's.
     */
    fun setWallpaper(display: dev.zlauncher.core.nativecore.WallpaperDisplay, uri: android.net.Uri?) {
        work("wall") {
            val file = uri?.let { copyPicked(it) }
            try {
                app.zl.core.call { it.setUserWallpaper(display, file?.absolutePath) }
            } finally {
                file?.delete()
            }
            null
        }
    }

    /** Copies a picked file to the cache keeping its extension; the core reads paths, not content URIs. */
    private fun copyPicked(uri: android.net.Uri): java.io.File {
        val resolver = app.zl.contentResolver
        val name = resolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c -> if (c.moveToFirst()) c.getString(0) else null } ?: uri.lastPathSegment.orEmpty()
        val file = java.io.File(app.zl.cacheDir, "wallpaper-pick." + name.substringAfterLast('.', ""))
        resolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } }
        return file
    }

    /** What an import says: the counts, and how many problems the validator found (listed on the themes page). */
    fun importMessage(report: dev.zlauncher.core.nativecore.ImportReport): UiMessage {
        problems.imported = report.issues
        val counts = listOf(report.themesAdded.size.toString(), report.packsAdded.size.toString())
        return if (report.selectionRestored && report.issues.isEmpty()) {
            UiMessage(dev.zlauncher.R.string.st_import_applied, counts)
        } else if (report.issues.isEmpty()) {
            UiMessage(dev.zlauncher.R.string.st_import_done, counts)
        } else {
            UiMessage(dev.zlauncher.R.string.st_import_done_problems, counts + report.issues.size.toString())
        }
    }

    /** Adds the ROM folder the user picked (a tree URI) and keeps the grant so emulators can open the games. */
    fun addTree(treeUri: String) {
        change { core -> dev.zlauncher.core.nativecore.pathOfSafTree(treeUri)?.let { core.addRoot(it, treeUri) } }
    }

    /** Builds the rows of the current page (also called by the key handler, outside any composition). */
    fun rows(theme: dev.zlauncher.ui.theme.ZTheme): List<SettingRow> = SettingsRows(app, this, theme, app.zl).build()

    /** Runs a longer job with the busy flag on; [job] returns the message to show when it is done. */
    fun work(rowId: String, job: suspend () -> UiMessage?) {
        app.viewModelScope.launch {
            busy = true
            resultRowRunning = rowId
            try {
                result = job()
                resultRow = rowId
                app.reloadTheme()
                reload()
            } catch (e: CoreException) {
                app.message = e.toMessage()
            } finally {
                busy = false
                resultRowRunning = null
            }
        }
    }
}

/** Milliseconds between two reads of the hashing status while a run is going. */
private const val HASH_POLL_MS = 1000L
