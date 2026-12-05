package dev.zlauncher.ui.home

import dev.zlauncher.core.nativecore.HomeWidget
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.LibraryMode
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.HeroTarget
import dev.zlauncher.nav.Overlay
import dev.zlauncher.nav.Screen
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.FocusRestorer
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme

/** Id of the Home in the focus memories. */
private const val HOME_ID = "home"

/** Focus key of a platform tile. */
private fun platformKey(id: String) = "p:$id"

/** Focus key of a game tile. */
fun gameKey(id: Long) = "g:$id"

/** Finds the default focus key for the library state. */
private fun initialHomeKey(ui: HomeUi): String? = when (ui.mode) {
    LibraryMode.SIMPLE -> ui.games.firstOrNull()?.let { gameKey(it.id) }
    else -> ui.platforms.firstOrNull()?.let { platformKey(it.id) }
}

/**
 * The Home: the dock on top and the library below, as one folder icon per platform (Smart Folders, three
 * columns, no labels) or as all the games (Simple). A opens or launches, Y on a game opens its menu,
 * Start opens the Start menu. What is focused is shown in the hero area of the other display.
 */
@Composable
fun HomeScreen(app: AppViewModel, vm: HomeViewModel = viewModel()) {
    val ui by vm.ui.collectAsState()
    val memory = app.memory(HOME_ID)
    LaunchedEffect(app.resumeTick) { vm.refresh() }
    LaunchedEffect(ui.platforms) { app.platforms = ui.platforms.map { it.id to it.name } }
    val firstKey = initialHomeKey(ui)
    val gridState = rememberLazyGridState()
    val dockOnTop = LocalZTheme.current.settings.dockOnTop
    val (widgets, widgetData) = rememberWidgets(app)
    val shownWidgets = if (ui.mode == LibraryMode.SIMPLE) emptyList() else widgets
    val level = LocalZTheme.current.settings.gridZoomLevel.toInt()
    val folderKeys = shownWidgets.map(::widgetKey) + ui.platforms.map { platformKey(it.id) }
    val arranged = rememberArrangedKeys(app, level, folderKeys)
    val gridKeys = if (ui.mode == LibraryMode.SIMPLE) ui.games.map { gameKey(it.id) } else arranged
    val dock: @Composable () -> Unit = {
        Dock(
            ui.dock,
            memory,
            { app.open(Screen.Drawer) },
            { app.launchApp(it.packageName) },
            { app.hero = HeroTarget.None },
            dockOnTop,
            // From the dock into the grid: the folder left last if it is on screen, else the first one
            // shown. Left to the geometric search, the focus got lost on the way.
            toGrid = { gridEntry(memory, gridKeys, gridState) },
            // Y on a docked app: its menu (unpin, file under a console, app info, uninstall), as in the drawer.
            onMenu = { app.overlay = Overlay.AppMenu(it.packageName, it.label, pinned = true) },
        )
    }
    Column(Modifier.fillMaxSize()) {
        if (dockOnTop) dock()
        HomeContent(ui, app, firstKey, gridState, memory, WidgetCells(shownWidgets, widgetData, arranged), Modifier.weight(1f))
        if (!dockOnTop) dock()
    }
    val target = firstKey ?: DOCK_ALL_APPS_KEY
    // A change of the zoom level puts the focus back on the element it was on, which may have scrolled out of view.
    FocusRestorer(memory, zoomRestoreTick(app.resumeTick, level), !ui.loading && app.overlay == null, target) { key ->
        gridKeys.indexOf(key).takeIf { it >= 0 }?.let { gridState.scrollToItem(it) }
    }
}

/** The grid element the dock leads to: the one focused last if it is on screen, else the first on screen. */
internal fun gridEntry(memory: FocusMemory, keys: List<String>, state: LazyGridState): FocusRequester =
    memory.entryOf(state.layoutInfo.visibleItemsInfo.map { it.index }.filter { it in keys.indices }.map { keys[it] })

/** The body of the Home: loading spinner, empty library prompt, or game/platform grid. */
@Composable
private fun HomeContent(
    ui: HomeUi,
    app: AppViewModel,
    firstKey: String?,
    gridState: LazyGridState,
    memory: FocusMemory,
    widgets: WidgetCells,
    modifier: Modifier = Modifier,
) {
    Box(modifier.gridPinchZoom(app)) {
        when {
            ui.loading -> Box(Modifier.fillMaxSize())
            firstKey == null -> EmptyLibrary { app.open(Screen.Settings) }
            ui.mode == LibraryMode.SIMPLE -> SimpleGames(app, ui.games, gridState, memory)
            else -> PlatformGrid(app, ui.platforms, gridState, memory, widgets)
        }
    }
}

/** The widgets the Home grid starts with (RF-64) and what they show. */
internal data class WidgetCells(
    /** The widgets turned on, in order. */
    val widgets: List<HomeWidget>,
    /** What they show. */
    val data: WidgetData,
    /** The keys of the widgets and folders in the order saved for the zoom level now (see [rememberArrangedKeys]). */
    val order: List<String>,
)

/** What a cell of the folder grid holds: a widget or a folder. */
private sealed interface HomeEntry {
    /** The focus key of the cell, also the key of the lazy grid item. */
    val key: String

    /** A widget of RF-64. */
    data class Widget(val widget: HomeWidget) : HomeEntry {
        override val key: String get() = widgetKey(widget)
    }

    /** A platform or Smart Folder. */
    data class Folder(val platform: dev.zlauncher.core.nativecore.PlatformEntry) : HomeEntry {
        override val key: String get() = platformKey(platform.id)
    }
}

/** The widgets and folders as cells, in the order of [order] (a key without a cell is skipped). */
private fun entriesOf(widgets: List<HomeWidget>, platforms: List<dev.zlauncher.core.nativecore.PlatformEntry>, order: List<String>): List<HomeEntry> {
    val all = widgets.map { HomeEntry.Widget(it) } + platforms.map { HomeEntry.Folder(it) }
    val byKey = all.associateBy { it.key }
    return order.mapNotNull { byKey[it] }.let { if (it.size == all.size) it else all }
}

/** The widgets and platform folders in the columns of the zoom level, each cell as tall as it is wide. */
@Composable
private fun PlatformGrid(
    app: AppViewModel,
    platforms: List<dev.zlauncher.core.nativecore.PlatformEntry>,
    state: LazyGridState,
    memory: FocusMemory,
    widgets: WidgetCells,
) {
    val spec = LocalGridSpec.current
    val tile: @Composable (dev.zlauncher.core.nativecore.PlatformEntry, Modifier) -> Unit = { platform, modifier ->
        PlatformTile(
            platform,
            {
                app.play(dev.zlauncher.core.nativecore.SoundAction.FOLDER_OPEN)
                app.open(Screen.Platform(platform.id, platform.name))
            },
            modifier.then(memory.track(platformKey(platform.id))),
            onFocused = { app.hero = HeroTarget.Platform(platform.id, platform.name) },
            // Y on any folder (Cocoon-like): open it, and what fits its kind (rename, delete, hide from the Home).
            onMenu = { app.overlay = Overlay.FolderMenu(platform) },
        )
    }
    if (spec.rows == 1) {
        OneRow(platforms, spec, Modifier.padding(top = 4.dp), tile)
        return
    }
    val columns = spec.platformColumns
    val topPadding = if (spec.rows == 0) 29.dp else 4.dp
    val entries = remember(platforms, widgets) { entriesOf(widgets.widgets, platforms, widgets.order) }
    val keys = remember(entries) { entries.map { it.key } }
    val pager = rememberGridPager(state, memory, keys, columns)
    PagingFrame(pager, jumper = rememberGridJumper(state, memory, keys, columns)) {
        LazyVerticalGrid(
            GridCells.Fixed(columns),
            Modifier.fillMaxSize().padding(end = pager.endGap(0.dp)),
            state,
            contentPadding = PaddingValues(top = topPadding),
            userScrollEnabled = pager == null,
        ) {
            items(entries, key = { it.key }) { entry ->
                when (entry) {
                    is HomeEntry.Widget -> WidgetTile(app, entry.widget, widgets.data, memory)
                    is HomeEntry.Folder -> tile(entry.platform, Modifier)
                }
            }
            pageFiller(pager, entries.size)
        }
    }
}

/** Simple library mode: all games in the folder-style grid, without a header. */
@Composable
private fun SimpleGames(app: AppViewModel, games: List<GameEntry>, state: LazyGridState, memory: FocusMemory) {
    Column(Modifier.fillMaxSize().padding(top = 36.dp)) {
        GameGrid(app, games, state, memory)
    }
}

/** What the Home shows when the library has no games: a hint and a button to the settings. */
@Composable
private fun EmptyLibrary(onSettings: () -> Unit) {
    val theme = LocalZTheme.current
    Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
        Text(stringResource(R.string.home_empty_title), color = theme.textPrimary, style = androidx.compose.material3.MaterialTheme.typography.titleLarge)
        Text(stringResource(R.string.home_empty_hint), color = theme.textSecondary, modifier = Modifier.padding(vertical = 12.dp).fillMaxWidth(0.8f))
        PadButton(stringResource(R.string.home_open_settings), onSettings)
        Box(Modifier.height(1.dp))
    }
}

/** Opens the Y menu of [game], remembering the tile it came from. */
fun openGameMenu(app: AppViewModel, game: GameEntry) {
    app.overlay = Overlay.GameMenu(game, gameKey(game.id))
}
