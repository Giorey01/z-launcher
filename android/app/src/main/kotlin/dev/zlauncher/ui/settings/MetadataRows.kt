package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Album
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Fingerprint
import androidx.compose.material.icons.rounded.Gamepad
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.PhotoLibrary
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Settings
import androidx.compose.material.icons.rounded.TextFields
import androidx.compose.material.icons.rounded.Timer
import androidx.compose.material.icons.rounded.Wifi
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.core.Connection
import dev.zlauncher.core.nativecore.FillField
import dev.zlauncher.core.nativecore.MetaConfig
import dev.zlauncher.core.nativecore.MetaMode
import dev.zlauncher.core.nativecore.MetaSource
import dev.zlauncher.core.nativecore.MetaTrigger
import dev.zlauncher.core.nativecore.SourceState
import dev.zlauncher.core.nativecore.SourceStatus
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.Screen
import dev.zlauncher.nav.UiMessage

/** Percent of a whole, for the overall bar. */
private const val PERCENT = 100L

/** Id of the "Run now" row. */
private const val RUN_ROW = "meta_run"

/** What a source row shows: its name, what it gives and its icon. */
private data class SourceInfo(val name: Int, val sub: Int, val icon: ImageVector)

/** The text of a source. */
private fun infoOf(source: MetaSource): SourceInfo = when (source) {
    MetaSource.STEAM_GRID_DB -> SourceInfo(R.string.st_meta_src_sgdb, R.string.st_meta_src_sgdb_sub, Icons.Rounded.Image)
    MetaSource.STEAM_STORE -> SourceInfo(R.string.st_meta_src_steam, R.string.st_meta_src_steam_sub, Icons.Rounded.Info)
    MetaSource.ESDE -> SourceInfo(R.string.st_meta_src_esde, R.string.st_meta_src_esde_sub, Icons.Rounded.Description)
    MetaSource.LIBRETRO_DB -> SourceInfo(R.string.st_meta_src_libretro, R.string.st_meta_src_libretro_sub, Icons.Rounded.Fingerprint)
    MetaSource.HLTB -> SourceInfo(R.string.st_meta_src_hltb, R.string.st_meta_src_hltb_sub, Icons.Rounded.Timer)
    MetaSource.SCREEN_SCRAPER -> SourceInfo(R.string.st_meta_src_ss, R.string.st_meta_src_ss_sub, Icons.Rounded.Search)
    MetaSource.THUMBNAILS -> SourceInfo(R.string.st_meta_src_thumbs, R.string.st_meta_src_thumbs_sub, Icons.Rounded.PhotoLibrary)
    MetaSource.GAME_TDB -> SourceInfo(R.string.st_meta_src_gametdb, R.string.st_meta_src_gametdb_sub, Icons.Rounded.Album)
    MetaSource.SWITCH -> SourceInfo(R.string.st_meta_src_switch, R.string.st_meta_src_switch_sub, Icons.Rounded.Gamepad)
}

/** The name of what a source is doing. */
private fun stateName(state: SourceState): Int = when (state) {
    SourceState.RUNNING -> R.string.st_meta_state_running
    SourceState.WAITING_FOR_WIFI -> R.string.st_meta_state_wifi
    SourceState.QUOTA_REACHED -> R.string.st_meta_state_quota
    SourceState.RATE_LIMITED -> R.string.st_meta_state_rate
    SourceState.UNAVAILABLE -> R.string.st_meta_state_unavailable
    SourceState.DONE -> R.string.st_meta_state_done
    SourceState.FAILED -> R.string.st_meta_state_failed
    SourceState.CANCELLED -> R.string.st_meta_state_cancelled
}

/** The name of a source, for titles outside this file. */
internal fun metaSourceName(source: MetaSource): Int = infoOf(source).name

/** The string of a field. */
private fun nameOf(field: FillField): Int = when (field) {
    FillField.TITLE -> R.string.st_meta_field_title
    FillField.DESCRIPTION -> R.string.st_meta_field_description
    FillField.RELEASE_DATE -> R.string.st_meta_field_release_date
    FillField.DEVELOPER -> R.string.st_meta_field_developer
    FillField.PUBLISHER -> R.string.st_meta_field_publisher
    FillField.GENRES -> R.string.st_meta_field_genres
    FillField.PLAYERS -> R.string.st_meta_field_players
    FillField.RATING -> R.string.st_meta_field_rating
    FillField.COVER -> R.string.st_meta_field_cover
    FillField.HERO -> R.string.st_meta_field_hero
    FillField.LOGO -> R.string.st_meta_field_logo
}

/** The modes in the order the dropdown lists them, with their strings. */
private val MODES = listOf(
    MetaMode.MISSING_ONLY to R.string.st_meta_mode_missing,
    MetaMode.CHOSEN_FIELDS to R.string.st_meta_mode_chosen,
    MetaMode.FORCE_ALL to R.string.st_meta_mode_force,
)

/** The image fields draw the image icon, the others the text one. */
private val ART_FIELDS = setOf(FillField.COVER, FillField.HERO, FillField.LOGO)

/**
 * The Metadata page of the library settings (RF-18, RF-19): the sources in priority order with a switch each, the
 * download rule, the mode of "Run now", the fields of the chosen-fields mode, and the run itself with its progress and
 * result. Every row is a pad target: a source row is a dropdown whose options are the positions and "Off", so Left and
 * Right (or A and the list) move a source up or down, and nothing needs a touch.
 */
class MetadataRows(private val app: AppViewModel, private val model: SettingsModel, private val context: Context) {
    /** A string resource. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The rows of the page; empty until the core's answer arrives. */
    fun root(): List<SettingRow> {
        val config = model.data.meta ?: return listOf(runRow())
        val rows = mutableListOf<SettingRow>()
        overallRow()?.let { rows += it }
        rows += config.sourcesOrder.map { sourceRow(it, config) }
        rows += screenScraperRow()
        rows += SettingRow(
            "meta_wifi",
            Icons.Rounded.Wifi,
            s(R.string.st_meta_wifi),
            s(R.string.st_meta_wifi_sub),
            Control.Switch(config.wifiOnly) { on -> save(config.copy(wifiOnly = on)) }
        )
        rows += modeRow(config)
        rows += SettingRow(
            "meta_fields",
            Icons.Rounded.TextFields,
            s(R.string.st_meta_fields),
            s(R.string.st_meta_fields_sub, config.chosenFields.size),
            Control.Chevron,
            onActivate = { model.push(Page.MetaFields) }
        )
        rows += runRow()
        return rows
    }

    /**
     * The games the source of the open page did not find, a heading per console and a row per game. A opens the game
     * sheet, where the title can be fixed; "Run now" then asks the source again.
     */
    fun unmatched(): List<SettingRow> {
        val games = model.data.unmatched
        if (games.isEmpty()) {
            return listOf(SettingRow("unm_none", Icons.Rounded.Search, s(R.string.st_meta_unmatched_none)))
        }
        val rows = mutableListOf<SettingRow>()
        var console: String? = null
        for (item in games) {
            val game = item.game
            if (game.platformId != console) {
                console = game.platformId
                rows += SettingRow("unm_head_$console", Icons.Rounded.Gamepad, game.platformName, s(R.string.st_meta_unmatched_open))
            }
            rows += SettingRow(
                "unm_${game.id}",
                Icons.Rounded.Search,
                game.displayTitle,
                null,
                Control.Chevron,
                onActivate = { app.open(Screen.GameInfo(game)) }
            )
        }
        return rows
    }

    /** A switch per field: the fields the Chosen fields mode replaces. */
    fun fields(): List<SettingRow> {
        val config = model.data.meta ?: return emptyList()
        return FillField.entries.map { field ->
            val icon = if (field in ART_FIELDS) Icons.Rounded.Image else Icons.Rounded.Description
            SettingRow(
                "meta_field_${field.name}",
                icon,
                s(nameOf(field)),
                null,
                Control.Switch(field in config.chosenFields) { on ->
                    val chosen = if (on) config.chosenFields + field else config.chosenFields - field
                    save(config.copy(chosenFields = chosen))
                }
            )
        }
    }

    /** One source: the dropdown picks its priority, or Off. The cursor follows the row to its new place. */
    private fun sourceRow(source: MetaSource, config: MetaConfig): SettingRow {
        val info = infoOf(source)
        val count = config.sourcesOrder.size
        val options = (1..count).map { s(R.string.st_meta_priority_n, it) } + s(R.string.st_meta_off)
        val selected = if (source in config.disabledSources) count else config.sourcesOrder.indexOf(source)
        return SettingRow(
            "meta_src_${source.name}",
            info.icon,
            s(info.name),
            progressLine(source) ?: s(R.string.st_meta_src_unmatched_hint, lastRun(source) ?: s(info.sub)),
            Control.Dropdown(options, selected) { choice -> place(source, choice, config) },
            onSecondary = { model.push(Page.Unmatched(source)) }
        )
    }

    /**
     * The ScreenScraper account: says whether this build can use the source and which account is stored; A opens the
     * editor (or explains why it cannot be used).
     */
    private fun screenScraperRow(): SettingRow {
        val state = model.data.screenScraper
        val user = state.user
        val subtitle = when {
            !state.available -> s(R.string.st_ss_unavailable)
            user != null -> s(R.string.st_ss_set, user)
            else -> s(R.string.st_ss_unset)
        }
        return SettingRow(
            "meta_ss_account",
            Icons.Rounded.Person,
            s(R.string.st_ss_title),
            subtitle,
            Control.Chevron,
            onActivate = {
                if (state.available) model.wantScreenScraper = true else app.message = UiMessage(R.string.msg_ss_unavailable)
            }
        )
    }

    /** The run going on now, `null` when none. */
    private fun running(): ArtDownload? = model.artDownload?.takeIf { model.resultRowRunning == RUN_ROW }

    /** The overall bar, shown at the top of the page while a run goes on. */
    private fun overallRow(): SettingRow? {
        val (done, total) = running()?.overall ?: return null
        val percent = if (total > 0) (done * PERCENT / total).toInt() else 0
        return SettingRow(
            "meta_overall",
            Icons.Rounded.Download,
            s(R.string.st_meta_overall, percent),
            s(R.string.st_meta_overall_sub, done, total),
            Control.Progress(if (total > 0) done.toFloat() / total else 0f)
        )
    }

    /** What [source] is doing in the run going on now: its own count and its state; `null` outside a run. */
    private fun progressLine(source: MetaSource): String? {
        val run = running()?.sources?.get(source) ?: return null
        val state = s(stateName(run.state))
        return if (run.total > 0 && run.state != SourceState.WAITING_FOR_WIFI) {
            s(R.string.st_meta_src_progress, state, run.done, run.total)
        } else {
            state
        }
    }

    /** What the last run did with [source], `null` before the first run or when the source did not take part. */
    private fun lastRun(source: MetaSource): String? {
        val report = model.metaReport?.sources?.firstOrNull { it.source == source } ?: return null
        val filled = report.filled.toInt()
        val notFound = report.notFound.toInt()
        return when {
            report.status == SourceStatus.UNAVAILABLE -> s(R.string.st_meta_src_unavailable)
            report.status == SourceStatus.QUOTA_REACHED -> s(R.string.st_meta_src_quota, filled)
            report.status == SourceStatus.MISSING_KEY -> s(R.string.st_meta_src_needs_key)
            report.byName > 0u -> s(R.string.st_meta_src_last_names, filled, notFound, report.byName.toInt())
            else -> s(R.string.st_meta_src_last, filled, notFound)
        }
    }

    /** Puts [source] at position [choice] (and on), or switches it off when [choice] is the last option. */
    private fun place(source: MetaSource, choice: Int, config: MetaConfig) {
        if (choice >= config.sourcesOrder.size) {
            save(config.copy(disabledSources = (config.disabledSources - source) + source))
            return
        }
        val order = config.sourcesOrder.toMutableList()
        order.remove(source)
        order.add(choice, source)
        model.row = choice
        save(config.copy(sourcesOrder = order, disabledSources = config.disabledSources - source))
    }

    /** What "Run now" fills: only missing, the chosen fields, or everything. */
    private fun modeRow(config: MetaConfig): SettingRow = SettingRow(
        "meta_mode",
        Icons.Rounded.Settings,
        s(R.string.st_meta_mode),
        s(R.string.st_meta_mode_sub),
        Control.Dropdown(MODES.map { s(it.second) }, MODES.indexOfFirst { it.first == config.mode }.coerceAtLeast(0)) { i ->
            save(config.copy(mode = MODES[i].first))
        }
    )

    /** Saves the choices; the lists read them back when the core is done. */
    private fun save(config: MetaConfig) = model.change { it.setMetadataConfig(config) }

    /** "Run now": runs the sources over the library; pressed again while it runs, it asks the run to stop. */
    private fun runRow(): SettingRow = SettingRow(
        RUN_ROW,
        Icons.Rounded.Download,
        s(R.string.st_meta_run),
        runSubtitle(),
        onActivate = ::run
    )

    /** The line under "Run now": the stop hint while it runs, else the last result. */
    private fun runSubtitle(): String {
        val running = running()
        val message = model.result?.takeIf { model.resultRow == RUN_ROW }
        return when {
            running?.overall != null -> s(R.string.st_meta_progress)
            model.busy && model.resultRowRunning == RUN_ROW -> s(R.string.st_working)
            else -> message?.let { formatUiMessage(context, it) } ?: s(R.string.st_meta_run_sub)
        }
    }

    /** Starts the run, or stops the one that is going. */
    private fun run() {
        val running = model.artDownload
        when {
            running != null -> running.requestCancel()
            model.busy -> Unit
            else -> {
                val download = ArtDownload()
                model.artDownload = download
                model.work(RUN_ROW) {
                    try {
                        val unmetered = Connection.unmetered(context)
                        app.zl.core.call { it.setMetadataLanguage(context.resources.configuration.locales[0].language) }
                        val trigger = MetaTrigger.Manual(null, null)
                        val report = app.zl.core.call { it.runMetadata(trigger, unmetered, download) }
                        model.metaReport = report
                        report.toMessage()
                    } finally {
                        model.artDownload = null
                    }
                }
            }
        }
    }
}
