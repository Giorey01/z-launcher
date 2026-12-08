package dev.zlauncher.pods.builtin.captures

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.Alignment
import dev.zlauncher.core.nativecore.CaptureKind
import dev.zlauncher.ui.common.BackPill
import dev.zlauncher.ui.common.FaintPill
import dev.zlauncher.ui.common.HeaderTitle
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.Capture
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme
import java.text.DateFormat
import java.util.Date
import kotlinx.coroutines.launch

/** Milliseconds in a second. */
private const val MS = 1000L

/** Width of a thumbnail of the gallery. */
private val THUMB_WIDTH = 200.dp

/** How the gallery groups the captures. */
internal enum class GalleryGroup {
    /** By game; captures without a game last. */
    GAME,

    /** By console. */
    CONSOLE,

    /** By day, newest first. */
    DATE,
}

/** The next grouping in the cycle game, console, date. */
internal fun GalleryGroup.next(): GalleryGroup = GalleryGroup.entries[(ordinal + 1) % GalleryGroup.entries.size]

/**
 * The captures grouped by [group], newest group first, as (title, captures) pairs; [games] names the games and their
 * consoles, [none] titles the captures without a game, [day] the date of a time in seconds. The order inside a group is
 * the one of [captures] (newest first).
 */
internal fun grouped(
    captures: List<Capture>,
    games: Map<Long, GameEntry>,
    group: GalleryGroup,
    none: String,
    day: (Long) -> String,
): List<Pair<String, List<Capture>>> {
    val key: (Capture) -> String = { c ->
        val game = c.gameId?.let(games::get)
        when (group) {
            GalleryGroup.GAME -> game?.displayTitle ?: none
            GalleryGroup.CONSOLE -> game?.platformName ?: none
            GalleryGroup.DATE -> day(c.takenAt)
        }
    }
    val groups = captures.groupBy(key).toList()
    return if (group == GalleryGroup.DATE) groups else groups.sortedBy { (title, _) -> title == none }
}

/** What the gallery shows: every capture and the games they are on. */
private data class Gallery(
    /** Every capture, newest first. */
    val captures: List<Capture>,
    /** The games of the library, by id. */
    val games: Map<Long, GameEntry>,
)

/**
 * The gallery of the Captures Pod (RF-66): every screenshot and video after a scan, grouped by game, console or day,
 * filtered by kind or mark. A opens one full size, Y marks it; B goes back.
 */
@Composable
fun CapturesGallery(host: PodHost) {
    val core = LocalContext.current.builtinServices().core
    var tick by remember { mutableIntStateOf(0) }
    val data by produceState<Gallery?>(null, tick) {
        value = runCatching {
            core.call {
                it.scanCaptures(emptyList())
                Gallery(it.captures(null), it.games(null).associateBy { g -> g.id })
            }
        }.getOrDefault(Gallery(emptyList(), emptyMap()))
    }
    var group by remember { mutableStateOf(GalleryGroup.GAME) }
    var filter by remember { mutableStateOf(CaptureFilter.ALL) }
    var open by remember { mutableStateOf<Capture?>(null) }
    val scope = rememberCoroutineScope()
    val change: (suspend () -> Unit) -> Unit = { block -> scope.launch { runCatching { block() }; tick++ } }
    val gallery = data ?: return Note(stringResource(R.string.cap_loading))
    open?.let { capture ->
        Viewer(host, capture.gameId, capture, core, change) { open = null }
        return
    }
    val none = stringResource(R.string.cap_no_game)
    val format = remember { DateFormat.getDateInstance(DateFormat.LONG) }
    val sections = grouped(filtered(gallery.captures, filter), gallery.games, group, none) { format.format(Date(it * MS)) }
    val theme = LocalZTheme.current
    Column(
        Modifier.fillMaxSize().background(theme.backgroundBrush()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        GalleryHeader(host, gallery.captures)
        Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            PadButton(stringResource(R.string.cap_group, groupLabel(group)), { group = group.next() })
            PadButton(stringResource(R.string.cap_filter, filterLabel(filter)), { filter = filter.next() })
        }
        if (sections.isEmpty()) return@Column Note(stringResource(R.string.cap_none_all))
        LazyColumn(verticalArrangement = Arrangement.spacedBy(18.dp), contentPadding = PaddingValues(bottom = 16.dp)) {
            items(sections, key = { it.first }) { (title, list) ->
                Section(title, list, { open = it }) { c -> change { core.call { it.setCaptureFavorite(c.path, !c.favorite) } } }
            }
        }
    }
}

/** The gallery's title, B to go back, and how many screenshots and videos there are. */
@Composable
private fun GalleryHeader(host: PodHost, captures: List<Capture>) {
    val shots = captures.count { it.kind == CaptureKind.SCREENSHOT }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        BackPill(onClick = { host.close() })
        HeaderTitle(stringResource(R.string.pod_captures_title), Modifier.padding(start = 12.dp).weight(1f))
        FaintPill {
            Text(
                stringResource(R.string.cap_counts, shots, captures.size - shots),
                color = LocalZTheme.current.textPrimary.copy(alpha = 0.75f),
                fontSize = 13.sp,
            )
        }
    }
}

/** The label of [group]. */
@Composable
private fun groupLabel(group: GalleryGroup): String = stringResource(
    when (group) {
        GalleryGroup.GAME -> R.string.cap_group_game
        GalleryGroup.CONSOLE -> R.string.cap_group_console
        GalleryGroup.DATE -> R.string.cap_group_date
    },
)

/** One group: an accent mark, its title and how many, then a row of thumbnails with their time. */
@Composable
private fun Section(title: String, captures: List<Capture>, onOpen: (Capture) -> Unit, onMark: (Capture) -> Unit) {
    val theme = LocalZTheme.current
    val time = remember { DateFormat.getTimeInstance(DateFormat.SHORT) }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Box(Modifier.size(width = 4.dp, height = 18.dp).background(theme.accentBrush(), RoundedCornerShape(2.dp)))
            Text(title, color = theme.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            Text(captures.size.toString(), color = theme.textSecondary, fontSize = 14.sp)
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            items(captures, key = { it.path }) { c ->
                Thumb(c, { onOpen(c) }, { onMark(c) }, Modifier.width(THUMB_WIDTH), time.format(Date(c.takenAt * MS)))
            }
        }
    }
}
