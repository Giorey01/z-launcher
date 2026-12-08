package dev.zlauncher.ui.settings

import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.LifecycleResumeEffect
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.common.BackPill
import dev.zlauncher.ui.common.HeaderTitle
import dev.zlauncher.ui.pad.FocusCursor
import dev.zlauncher.ui.theme.LocalBackdrop
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel
import dev.zlauncher.ui.theme.ZTheme
import kotlin.math.roundToInt

/** Width of the category rail. */
private val RAIL_WIDTH = 243.dp

/** Where the rail starts, from the top. */
private val RAIL_TOP = 76.dp

/** Distance of the list panel from the top. */
private val LIST_TOP = 64.dp

/** Height of the glass band behind the header. */
private val HEADER_BAND = 50.dp

@Composable
private fun personalizationSubpageTitle(page: Page): String? = when (page) {
    Page.GlassOptions -> stringResource(R.string.st_glass_options)
    Page.Wallpapers -> stringResource(R.string.st_wallpapers)
    Page.Grid -> stringResource(R.string.st_grid)
    Page.HomeFolders -> stringResource(R.string.st_home_folders)
    Page.AppIconStyle -> stringResource(R.string.st_app_icon_style)
    Page.HeroSettings -> stringResource(R.string.st_hero_settings)
    Page.DockStyle -> stringResource(R.string.st_dock_style)
    Page.SoundSettings -> stringResource(R.string.st_sound_settings)
    Page.JinglesSettings -> stringResource(R.string.st_jingles_settings)
    Page.Animation -> stringResource(R.string.st_animation_style)
    Page.NowPlaying -> stringResource(R.string.st_now_playing_style)
    else -> null
}

/** Title of a page: the category name on the root, the page's own name on a subpage. */
@Composable
private fun pageTitle(model: SettingsModel): String =
    personalizationSubpageTitle(model.page) ?: metadataPageTitle(model.page) ?: systemPageTitle(model.page) ?: when (val page = model.page) {
        Page.Root -> stringResource(R.string.st_title)
        Page.Themes -> stringResource(R.string.st_theme)
        Page.PackLayers -> stringResource(R.string.st_packs)
        is Page.Packs -> stringResource(packTitleRes(page.category))
        Page.Roots -> stringResource(R.string.st_roots)
        Page.Emulators -> stringResource(R.string.st_emulators)
        Page.MissingGames -> stringResource(R.string.st_missing_games)
        is Page.ThemeIssues -> page.title
        else -> ""
    }

/** Title of a system or library tool page (overlay, emulator updates, backup, rescan), or null when [page] is not one. */
@Composable
private fun systemPageTitle(page: Page): String? = when (page) {
    Page.Overlay -> stringResource(R.string.st_overlay)
    Page.Perf -> stringResource(R.string.pod_perf_settings_title)
    Page.Remap -> stringResource(R.string.st_remap)
    Page.HomeWidgets -> stringResource(R.string.st_home_widgets)
    Page.EmulatorUpdates -> stringResource(R.string.st_emu_updates)
    Page.Backup -> stringResource(R.string.st_backup)
    Page.PcGames -> stringResource(R.string.st_pc)
    Page.RescanConsoles -> stringResource(R.string.st_rescan_console)
    else -> null
}

/** Title of a metadata page, or null when [page] is not one. */
@Composable
private fun metadataPageTitle(page: Page): String? = when (page) {
    Page.Metadata -> stringResource(R.string.st_metadata)
    Page.MetaFields -> stringResource(R.string.st_meta_fields_title)
    is Page.Unmatched -> stringResource(R.string.st_meta_unmatched_title, stringResource(metaSourceName(page.source)))
    else -> null
}

private fun packTitleRes(category: dev.zlauncher.core.nativecore.AssetCategory): Int = when (category) {
    dev.zlauncher.core.nativecore.AssetCategory.ICON_OVERLAYS -> R.string.st_pack_overlays
    dev.zlauncher.core.nativecore.AssetCategory.SMART_FOLDERS -> R.string.st_pack_folders
    else -> R.string.st_pack_sounds
}

/**
 * The main part of the settings: the header, the category rail on the left and the list of rows on the right.
 * Shown on the big display in the dual-screen mode (the grid display shows [SettingsAside]) and full screen in
 * the single-screen mode. The pickers for a theme ZIP and a ROM folder are opened from here when the model asks.
 */
@Composable
fun SettingsMain(app: AppViewModel) {
    val theme = LocalZTheme.current
    val model = app.settings
    val context = LocalContext.current
    val rows = rememberRows(app, theme, context)
    PickerEffects(model)
    BackupPickerEffect(model.backup)
    CompositionLocalProvider(LocalBackdrop provides null) {
        Box(Modifier.fillMaxSize().background(theme.backgroundBrush())) {
            val bandBrush = Brush.verticalGradient(
                listOf(theme.textPrimary.copy(alpha = 0.16f), Color.Transparent)
            )
            Box(Modifier.fillMaxWidth().height(HEADER_BAND).background(bandBrush))
            Row(Modifier.padding(start = 8.dp, top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                BackPill()
                HeaderTitle(pageTitle(model), Modifier.padding(start = 12.dp))
            }
            Rail(model, Modifier.padding(start = 16.dp, top = RAIL_TOP).width(RAIL_WIDTH))
            SettingsList(model, rows, Modifier.padding(start = 16.dp + RAIL_WIDTH + 26.dp, top = LIST_TOP, end = 30.dp).fillMaxHeight().fillMaxWidth())
        }
    }
}

/**
 * The rows of the current page. They are rebuilt when any state they read changes, so a page never shows an old value
 * because its state was left out of a list of keys. The keys cover what is not Compose state: the theme revision, and
 * a resume, after which a system permission may have changed.
 */
@Composable
internal fun rememberRows(app: AppViewModel, theme: ZTheme, context: Context): List<SettingRow> {
    var resumes by remember { mutableIntStateOf(0) }
    LifecycleResumeEffect(Unit) {
        resumes++
        onPauseOrDispose {}
    }
    val rows by remember(app, theme, context, theme.revision, resumes) {
        derivedStateOf { SettingsRows(app, app.settings, theme, context).build() }
    }
    return rows
}

/** Opens the system pickers when the model asks for them and hands the result back. */
@Composable
private fun PickerEffects(model: SettingsModel) {
    val context = LocalContext.current
    val zip = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let(model::importZip) }
    val folder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            context.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            model.addTree(uri.toString())
        }
    }
    val wallpaper = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        val display = model.wantWallpaper
        model.wantWallpaper = null
        if (uri != null && display != null) model.setWallpaper(display, uri)
    }
    LaunchedEffect(model.wantWallpaper) {
        if (model.wantWallpaper != null) wallpaper.launch(arrayOf("image/*", "video/mp4", "video/webm"))
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/zip")) { uri ->
        uri?.let(model::exportZip)
    }
    LaunchedEffect(model.wantExport) {
        model.wantExport?.let { name ->
            model.wantExport = null
            export.launch(name)
        }
    }
    LaunchedEffect(model.wantZip) {
        if (model.wantZip) {
            model.wantZip = false
            zip.launch(arrayOf("application/zip", "application/x-zip-compressed", "application/octet-stream"))
        }
    }
    LaunchedEffect(model.wantFolder) {
        if (model.wantFolder) {
            model.wantFolder = false
            folder.launch(null)
        }
    }
}

/** The scrolling list of rows in one glass panel, with a down arrow when there is more below. */
@Composable
private fun SettingsList(model: SettingsModel, rows: List<SettingRow>, modifier: Modifier) {
    val state = rememberLazyListState()
    LaunchedEffect(model.row, model.page, model.category) {
        val offset = -(state.layoutInfo.viewportSize.height / 3)
        state.animateScrollToItem(model.row.coerceIn(0, (rows.size - 1).coerceAtLeast(0)), offset)
    }
    OpenDropdownInView(state, model)
    Box(modifier) {
        ZPanel(Modifier.fillMaxSize(), RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp), elevation = 6.dp) {
            LazyColumn(Modifier.fillMaxSize(), state) {
                itemsIndexed(rows, key = { _, r -> r.id }) { index, row ->
                    Column {
                        row.section?.let { SectionTitle(it) }
                        SettingRowItem(row, dropdownIndex = if (index == model.row) model.dropdown else -1)
                    }
                }
            }
            if (state.canScrollForward) {
                Icon(
                    Icons.Rounded.KeyboardArrowDown,
                    null,
                    Modifier.align(Alignment.BottomCenter).padding(bottom = 4.dp),
                    tint = LocalZTheme.current.accentStart
                )
            }
        }
        if (!model.inRail && model.dropdown < 0) RowCursor(state, model.row, headed = rows.getOrNull(model.row)?.section != null)
    }
}

/**
 * Keeps an open dropdown on screen: when the card under the row runs past the bottom of the list, the list scrolls up by
 * as much as it needs, never so far that the row itself leaves the top. Also when the highlight moves the card's window.
 */
@Composable
private fun OpenDropdownInView(state: androidx.compose.foundation.lazy.LazyListState, model: SettingsModel) {
    val open = model.dropdown >= 0
    LaunchedEffect(open, model.row, model.dropdown) {
        if (!open) return@LaunchedEffect
        withFrameNanos { }
        val info = state.layoutInfo.visibleItemsInfo.firstOrNull { it.index == model.row } ?: return@LaunchedEffect
        val overflow = info.offset + info.size - state.layoutInfo.viewportEndOffset
        if (overflow > 0) state.animateScrollBy(overflow.coerceAtMost(info.offset.coerceAtLeast(0)).toFloat())
    }
}

/** Height of the title of a group of rows. */
private val SectionTitleHeight = 46.dp

/** The title of a group of rows, in the accent colour, with the room Cocoon leaves between its cards. */
@Composable
private fun SectionTitle(text: String) {
    val theme = LocalZTheme.current
    Box(Modifier.fillMaxWidth().height(SectionTitleHeight).padding(start = 28.dp, bottom = 6.dp), contentAlignment = Alignment.BottomStart) {
        Text(text.uppercase(), color = theme.accentStart, fontSize = 14.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.5.sp)
    }
}

/** The cursor brackets over the focused row, drawn outside the panel's clip so they may overhang its edge. */
@Composable
private fun RowCursor(state: androidx.compose.foundation.lazy.LazyListState, index: Int, headed: Boolean) {
    val density = androidx.compose.ui.platform.LocalDensity.current
    val dividerPx = with(density) { 1.5.dp.toPx() }
    // The title of a group sits inside the row's item, above the row: the cursor leaves it out.
    val headPx = if (headed) with(density) { SectionTitleHeight.roundToPx() } else 0
    Box(
        Modifier.fillMaxWidth().layout { measurable, constraints ->
            // Read while laying out, after the list placed its rows in this same frame: read while composing,
            // the position was a frame behind and the cursor trailed the row during a scroll.
            val info = state.layoutInfo.visibleItemsInfo.firstOrNull { it.index == index }
            if (info == null) {
                layout(0, 0) {}
            } else {
                val height = (info.size - headPx - dividerPx).roundToInt().coerceAtLeast(0)
                val placeable = measurable.measure(constraints.copy(minHeight = height, maxHeight = height))
                layout(placeable.width, height) { placeable.place(0, info.offset + headPx) }
            }
        },
    ) {
        FocusCursor(Modifier.matchParentSize(), 5.dp, 26.dp)
    }
}

/** The category rail: the selected category is a card with its subtitle, the others plain rows. */
@Composable
private fun Rail(model: SettingsModel, modifier: Modifier) {
    Column(modifier) {
        SearchPill(Modifier.padding(bottom = 14.dp))
        Category.entries.forEach { category ->
            RailItem(category, selected = category == model.category, cursor = model.inRail && category == model.category)
        }
    }
}
