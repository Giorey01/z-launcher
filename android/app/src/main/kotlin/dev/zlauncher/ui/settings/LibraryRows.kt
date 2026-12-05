package dev.zlauncher.ui.settings

import dev.zlauncher.ui.picker.shownName
import dev.zlauncher.ui.menus.orderLabel
import dev.zlauncher.core.nativecore.SortOrder
import androidx.compose.material.icons.automirrored.rounded.Sort
import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CreateNewFolder
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Fingerprint
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SportsEsports
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.ViewModule
import androidx.compose.material.icons.rounded.VisibilityOff
import dev.zlauncher.R
import dev.zlauncher.core.NewArt
import dev.zlauncher.core.RomHashing
import dev.zlauncher.core.nativecore.HashRun
import dev.zlauncher.core.nativecore.LibraryMode
import dev.zlauncher.core.nativecore.ScanEvent
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.HIDDEN_FOLDER
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.UiMessage

/** A scan listener that ignores the progress (the settings only show the result). */
private object SilentScan : ScanListener {
    /** Progress is not shown here. */
    override fun onEvent(event: ScanEvent) = Unit
}

/** Rows of the Library and data category: folders, library mode, emulators, media import and scan. */
class LibraryRows(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The result of the job row [id] ran last, "Working…" while it runs, or [default]. */
    private fun resultOr(id: String, default: String): String {
        val progress = model.artDownload?.done?.takeIf { model.resultRowRunning == id }
        val message = model.result?.takeIf { model.resultRow == id }
        return when {
            progress != null -> s(R.string.st_sgdb_progress, progress.first, progress.second)
            model.busy && model.resultRowRunning == id -> s(R.string.st_working)
            else -> message?.let { formatUiMessage(context, it) } ?: default
        }
    }

    /** The root list of the category. */
    fun root(): List<SettingRow> {
        val rows = mutableListOf<SettingRow>()
        rows += SettingRow(
            "roots",
            Icons.Rounded.Folder,
            s(R.string.st_roots),
            s(R.string.st_roots_sub),
            Control.Chevron,
            onActivate = { model.push(Page.Roots) }
        )
        rows += listOf(modeRow(), defaultSortRow())
        rows += SettingRow(
            "hidden",
            Icons.Rounded.VisibilityOff,
            s(R.string.st_hidden_games),
            s(R.string.st_hidden_games_sub),
            Control.Chevron,
            onActivate = { app.open(Screen.Platform(HIDDEN_FOLDER, s(R.string.folder_hidden))) }
        )
        rows += listOf(MissingRows(app, model, context).entry(), pcEntry())
        rows += SettingRow(
            "emus",
            Icons.Rounded.Memory,
            s(R.string.st_emulators),
            s(R.string.st_emulators_sub),
            Control.Chevron,
            onActivate = { model.push(Page.Emulators) }
        )
        rows += SettingRow(
            "media",
            Icons.Rounded.Image,
            s(R.string.st_media),
            resultOr("media", s(R.string.st_media_sub)),
            onActivate = ::importMedia
        )
        rows += playTimeRow()
        rows += metadataRows()
        rows += listOf(hashRow(), scanRow(), RescanRows(app, model, context).entry())
        return rows
    }

    /** Smart folders per console, or one list of every game. */
    private fun modeRow(): SettingRow {
        val modes = listOf(LibraryMode.SMART, LibraryMode.SIMPLE)
        val modeNames = listOf(s(R.string.ob_mode_smart), s(R.string.ob_mode_simple))
        val modeIndex = modes.indexOf(model.data.libraryMode).coerceAtLeast(0)
        return SettingRow(
            "mode",
            Icons.Rounded.ViewModule,
            s(R.string.st_library_mode),
            s(R.string.st_library_mode_sub),
            Control.Dropdown(modeNames, modeIndex) { i -> model.change { it.setLibraryMode(modes[i]) } }
        )
    }

    /**
     * The order of every folder the user gave none of its own (Recent, Most played and New keep theirs). The manual
     * order is missing: only a manual folder has one.
     */
    private fun defaultSortRow(): SettingRow {
        val orders = listOf(SortOrder.NAME, SortOrder.LAST_PLAYED, SortOrder.PLAY_TIME, SortOrder.ADDED, SortOrder.RATING)
        val chosen = orders.indexOf(model.data.defaultSort ?: SortOrder.NAME).coerceAtLeast(0)
        return SettingRow(
            "default_sort",
            Icons.AutoMirrored.Rounded.Sort,
            s(R.string.st_default_sort),
            s(R.string.st_default_sort_sub),
            Control.Dropdown(orders.map { s(orderLabel(it)) }, chosen) { i ->
                model.change(refreshHome = true) { it.setSortOrder(null, orders[i].takeUnless { o -> o == SortOrder.NAME }) }
            },
        )
    }

    /** The row that opens the PC games page (RF-94). */
    private fun pcEntry() = SettingRow(
        "pc_games", Icons.Rounded.SportsEsports, s(R.string.st_pc), s(R.string.st_pc_sub), Control.Chevron,
        onActivate = { model.push(Page.PcGames) },
    )

    /** Usage access, for the play time: says whether it is given; A opens the system page where it is given. */
    private fun playTimeRow(): SettingRow {
        val granted = app.zl.sessions.hasUsageAccess()
        return SettingRow(
            "usage_access",
            Icons.Rounded.Timer,
            s(R.string.st_play_time),
            s(if (granted) R.string.st_play_time_on else R.string.st_play_time_off),
            Control.Chevron,
            onActivate = {
                val intent = Intent(Settings.ACTION_USAGE_ACCESS_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                runCatching { context.startActivity(intent) }
            }
        )
    }

    /** The SteamGridDB download and the ES-DE gamelist import. */
    private fun metadataRows(): List<SettingRow> = listOf(
        SettingRow(
            "sgdb_art",
            Icons.Rounded.Download,
            s(R.string.st_sgdb_download),
            resultOr("sgdb_art", s(R.string.st_sgdb_download_sub)),
            onActivate = ::downloadArt
        ),
        SettingRow(
            "steam_details",
            Icons.Rounded.Info,
            s(R.string.st_steam_details),
            resultOr("steam_details", s(R.string.st_steam_details_sub)),
            onActivate = ::downloadSteamDetails
        ),
        SettingRow(
            "metadata",
            Icons.Rounded.Fingerprint,
            s(R.string.st_metadata),
            s(R.string.st_metadata_sub),
            Control.Chevron,
            onActivate = { model.push(Page.Metadata) }
        ),
        SettingRow(
            "gamelists",
            Icons.Rounded.Description,
            s(R.string.st_gamelists),
            resultOr("gamelists", s(R.string.st_gamelists_sub)),
            onActivate = ::importGamelists
        ),
    )

    /**
     * Downloads the missing covers, heroes and logos of the whole library from SteamGridDB; pressed again while it
     * runs, it asks the download to stop.
     */
    private fun downloadArt() {
        val running = model.artDownload
        when {
            running != null -> running.requestCancel()
            model.busy -> Unit
            !model.data.hasSgdbKey -> app.message = UiMessage(R.string.msg_sgdb_need_key)
            else -> startDownload()
        }
    }

    /** Starts the download of the whole library, with its progress shown on the row. */
    private fun startDownload() {
        val download = ArtDownload()
        model.artDownload = download
        model.work("sgdb_art") {
            try {
                app.zl.core.call { it.scrapeImages(null, null, download) }.toMessage()
            } finally {
                model.artDownload = null
            }
        }
    }

    /**
     * Fetches the store details of the Steam games that have no description (free, no key); pressed again while it
     * runs, it asks the run to stop.
     */
    private fun downloadSteamDetails() {
        val running = model.artDownload
        when {
            running != null -> running.requestCancel()
            model.busy -> Unit
            else -> {
                val download = ArtDownload()
                model.artDownload = download
                model.work("steam_details") {
                    try {
                        app.zl.core.call { it.fetchSteamDetails(null, null, download) }.toSteamDetailsMessage()
                    } finally {
                        model.artDownload = null
                    }
                }
            }
        }
    }

    /** Reads the ES-DE gamelists and reports how many games got their description, year and so on. */
    private fun importGamelists() {
        if (model.busy) return
        model.work("gamelists") {
            val matched = app.zl.core.call { it.importEsdeGamelists() }
            UiMessage(R.string.st_gamelists_result, listOf(matched.toString()))
        }
    }

    /** The checksums of the ROM files: how much of the library is covered; A starts the hashing or stops it. */
    private fun hashRow(): SettingRow = SettingRow(
        "rom_hashes",
        Icons.Rounded.Fingerprint,
        s(R.string.st_hashes),
        hashSubtitle(),
        onActivate = model::toggleHashing
    )

    /** What the hashing row says: progress while it runs, else how many games are covered. */
    private fun hashSubtitle(): String {
        val status = model.hashStatus ?: return s(R.string.st_hashes_sub)
        return when {
            status.run == HashRun.STOPPING -> s(R.string.st_hashes_stopping)
            status.run == HashRun.RUNNING -> s(R.string.st_hashes_running, status.done.toInt(), status.total.toInt())
            status.libraryGames == 0u -> s(R.string.st_hashes_sub)
            else -> s(R.string.st_hashes_done, status.libraryHashed.toInt(), status.libraryGames.toInt())
        }
    }

    /** The "scan the library" action. */
    private fun scanRow(): SettingRow = SettingRow(
        "scan",
        Icons.Rounded.Refresh,
        s(R.string.st_rescan),
        resultOr("scan", s(R.string.st_rescan_sub)),
        onActivate = ::scan
    )

    /** Runs the media import and reports how many images were matched. */
    private fun importMedia() {
        if (model.busy) return
        model.work("media") {
            val report = app.zl.core.call { it.importMedia() }
            UiMessage(R.string.st_media_result, listOf(report.counts.sumOf { it.count.toInt() }.toString(), report.unmatched.toString()))
        }
    }

    /** Scans the enabled folders and reports what was found. */
    private fun scan() {
        if (model.busy) return
        model.work("scan") {
            val since = NewArt.now()
            val summary = app.zl.core.call { it.scan(SilentScan) }
            NewArt.afterScan(app.zl, since, summary.added) { app.resumeTick++ }
            RomHashing.afterScan(app.zl)
            model.refreshHash()
            UiMessage(R.string.st_scan_result, listOf(summary.added.toString(), summary.updated.toString(), summary.missing.toString()))
        }
    }

    /** The ROM folders with a switch each (Y removes one), the add action and the scan. */
    fun roots(): List<SettingRow> {
        val rows = model.data.roots.map { root ->
            SettingRow(
                "r:${root.id}",
                Icons.Rounded.Folder,
                root.path,
                s(R.string.st_root_hint),
                Control.Switch(root.enabled) { on -> model.change { it.setRootEnabled(root.id, on) } },
                onSecondary = { model.change { it.removeRoot(root.id) } }
            )
        }
        val addRow = SettingRow(
            "add",
            Icons.Rounded.CreateNewFolder,
            s(R.string.st_root_add),
            s(R.string.st_root_add_sub),
            onActivate = { model.wantFolder = true }
        )
        return rows + addRow + scanRow()
    }

    /** The default emulator of each platform as a dropdown of the installed candidates. */
    fun emulators(): List<SettingRow> = listOf(EmulatorUpdateRows(model, context).entry()) + model.data.emulators.map { platform ->
        val names = platform.candidates.map { c -> c.coreName?.let { s(R.string.ob_emu_with_core, c.shownName, it) } ?: c.shownName }
        val current = platform.candidates.indexOfFirst { it.profile == platform.current?.profile }.coerceAtLeast(0)
        val control = if (names.isEmpty()) {
            Control.Value(s(R.string.st_emulators_none))
        } else {
            Control.Dropdown(names, current) { i ->
                model.change { it.setPlatformDefault(platform.platformId, platform.candidates[i].profile) }
            }
        }
        SettingRow("e:${platform.platformId}", Icons.Rounded.Memory, platform.platformName, null, control)
    }
}
