package dev.zlauncher.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.HomeWidget
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.HeroTarget
import dev.zlauncher.nav.Screen
import dev.zlauncher.ui.art.ArtImage
import dev.zlauncher.ui.info.formatDuration
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.TileSurface
import dev.zlauncher.ui.theme.LocalZTheme
import java.text.DateFormat
import java.util.Date
import java.util.TimeZone
import kotlinx.coroutines.delay

/** Milliseconds in a second. */
private const val MS = 1000L

/** How often the clock is redrawn, in milliseconds. */
private const val CLOCK_TICK_MS = 10_000L

/** Covers the Recent widget shows. */
private const val RECENT_COVERS = 4

/** Id of the Recent Smart Folder. A format fact of the core. */
private const val RECENT_FOLDER = "@recent"

/** Focus key of the widget [widget]. */
internal fun widgetKey(widget: HomeWidget): String = "w:" + widget.name

/** What the widgets show, read once each time the Home comes to the front. */
internal data class WidgetData(
    /** The games played last, newest first. */
    val recent: List<GameEntry> = emptyList(),
    /** The game picked at random. */
    val random: GameEntry? = null,
    /** Seconds played today. */
    val todaySeconds: Long = 0,
    /** The screenshot picked at random. */
    val image: String? = null,
)

/** The widgets turned on and what they show; read again at every [AppViewModel.resumeTick]. */
@Composable
internal fun rememberWidgets(app: AppViewModel): Pair<List<HomeWidget>, WidgetData> {
    val state by produceState(emptyList<HomeWidget>() to WidgetData(), app.resumeTick) {
        value = runCatching {
            app.zl.core.call { core ->
                val on = core.homeWidgets()
                if (on.isEmpty()) return@call on to WidgetData()
                val now = System.currentTimeMillis()
                val seed = (now / MS).toULong() xor app.resumeTick.toULong()
                val today = core.todayPlay(now / MS, TimeZone.getDefault().getOffset(now) / MS)
                on to WidgetData(core.games(RECENT_FOLDER).take(RECENT_COVERS), core.randomGame(seed), today.totalSeconds, core.randomScreenshot(seed))
            }
        }.getOrDefault(emptyList<HomeWidget>() to WidgetData())
    }
    return state
}

/** One widget as a square tile of the Home grid. */
@Composable
internal fun WidgetTile(app: AppViewModel, widget: HomeWidget, data: WidgetData, memory: FocusMemory) {
    val last = data.recent.firstOrNull()
    val onOpen: () -> Unit = when (widget) {
        HomeWidget.LAST_PLAYED -> { { last?.let(app::launchGame) } }
        HomeWidget.RANDOM_GAME -> { { data.random?.let(app::launchGame) } }
        HomeWidget.RECENT -> { { app.open(Screen.Platform(RECENT_FOLDER, app.platforms.firstOrNull { it.first == RECENT_FOLDER }?.second.orEmpty())) } }
        else -> { {} }
    }
    val heroGame = if (widget == HomeWidget.RANDOM_GAME) data.random else last.takeIf { widget == HomeWidget.LAST_PLAYED }
    PadTile(
        onOpen,
        Modifier.fillMaxWidth().aspectRatio(1f).padding(6.dp).then(memory.track(widgetKey(widget))),
        surface = TileSurface.NONE,
        onFocused = { app.hero = heroGame?.let { HeroTarget.Game(it) } ?: HeroTarget.None },
    ) {
        Box(Modifier.fillMaxSize().clip(RoundedCornerShape(18.dp)).background(LocalZTheme.current.cardBrush())) {
            WidgetBody(widget, data)
        }
    }
}

/** What a widget draws inside its tile. */
@Composable
private fun WidgetBody(widget: HomeWidget, data: WidgetData) {
    when (widget) {
        HomeWidget.CLOCK -> Clock()
        HomeWidget.LAST_PLAYED -> Cover(data.recent.firstOrNull(), stringResource(R.string.widget_last_played))
        HomeWidget.RANDOM_GAME -> Cover(data.random, stringResource(R.string.widget_random))
        HomeWidget.RECENT -> RecentCovers(data.recent)
        HomeWidget.TODAY -> Today(data.todaySeconds)
        HomeWidget.IMAGE -> data.image?.let { ArtImage(it, Modifier.fillMaxSize(), ContentScale.Crop) }
            ?: Caption(stringResource(R.string.widget_no_image))
    }
}

/** The time, large, and the date under it; redrawn every few seconds. */
@Composable
private fun Clock() {
    var now by remember { mutableLongStateOf(System.currentTimeMillis()) }
    LaunchedEffect(Unit) {
        while (true) {
            delay(CLOCK_TICK_MS)
            now = System.currentTimeMillis()
        }
    }
    val theme = LocalZTheme.current
    Column(Modifier.fillMaxSize(), Arrangement.Center, Alignment.CenterHorizontally) {
        Text(DateFormat.getTimeInstance(DateFormat.SHORT).format(Date(now)), color = theme.textPrimary, fontSize = 30.sp, fontWeight = FontWeight.Bold)
        Text(DateFormat.getDateInstance(DateFormat.MEDIUM).format(Date(now)), color = theme.textSecondary, fontSize = 13.sp)
    }
}

/** A game's cover with a label at the bottom; the label alone when there is no game. */
@Composable
private fun Cover(game: GameEntry?, label: String) {
    Box(Modifier.fillMaxSize()) {
        game?.icon?.let { ArtImage(it, Modifier.fillMaxSize(), ContentScale.Crop) }
        val text = game?.let { label + "\n" + it.displayTitle } ?: label
        Text(
            text,
            Modifier.align(Alignment.BottomStart).fillMaxWidth().background(Color.Black.copy(alpha = 0.55f)).padding(6.dp),
            color = Color.White,
            fontSize = 11.sp,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Up to four covers of the games played last, two by two. */
@Composable
private fun RecentCovers(games: List<GameEntry>) {
    if (games.isEmpty()) return Caption(stringResource(R.string.widget_recent_none))
    Column(Modifier.fillMaxSize().padding(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        for (pair in games.chunked(2)) {
            Row(Modifier.weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                for (game in pair) {
                    Box(Modifier.weight(1f).fillMaxSize().clip(RoundedCornerShape(8.dp))) {
                        ArtImage(game.icon, Modifier.fillMaxSize(), ContentScale.Crop)
                    }
                }
            }
        }
    }
}

/** The time played today. */
@Composable
private fun Today(seconds: Long) {
    val theme = LocalZTheme.current
    val context = LocalContext.current
    Column(Modifier.fillMaxSize().padding(8.dp), Arrangement.Center, Alignment.CenterHorizontally) {
        Text(stringResource(R.string.widget_today), color = theme.textSecondary, fontSize = 13.sp)
        Text(formatDuration(context, seconds), color = theme.textPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
    }
}

/** A short text in the middle of a widget. */
@Composable
private fun Caption(text: String) {
    Box(Modifier.fillMaxSize().padding(8.dp), contentAlignment = Alignment.Center) {
        Text(text, color = LocalZTheme.current.textSecondary, fontSize = 12.sp, textAlign = TextAlign.Center)
    }
}
