package dev.zlauncher.pods.builtin

import android.text.format.DateFormat
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import dev.zlauncher.core.CoreProvider
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.Achievement
import dev.zlauncher.core.nativecore.AchievementSet
import dev.zlauncher.core.nativecore.AchievementSource
import dev.zlauncher.core.nativecore.AchievementsProblem
import dev.zlauncher.core.nativecore.AchievementsView
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme
import java.util.Date
import java.util.Locale

/** Size of an achievement's icon. */
private val ICON_SIZE = 56.dp

/** Opacity of the icon and the text of a locked achievement. */
private const val LOCKED_ALPHA = 0.55f

/** Milliseconds in a second. */
private const val MS = 1000L

/** Which achievements the list shows. */
private enum class Show {
    /** All of them. */
    ALL,

    /** The ones the user has. */
    UNLOCKED,

    /** The ones still to win. */
    LOCKED,
}

/** The next filter in the cycle All, Unlocked, Locked. */
private fun Show.next(): Show = Show.entries[(ordinal + 1) % Show.entries.size]

/** What the tab has to show: nothing yet, the reading, or a failure to even ask. */
private sealed interface TabState {
    /** The first reading is on its way. */
    data object Loading : TabState

    /** The core answered. */
    data class Ready(
        /** What it said. */
        val view: AchievementsView,
    ) : TabState
}

/** The tab of a game's sheet (RF-32, RF-54, RF-56): the achievements, or why there are none and what to do. */
@Composable
fun AchievementsTab(host: PodHost, game: GameEntry) {
    val core = LocalContext.current.builtinServices().core
    var refresh by remember { mutableIntStateOf(0) }
    val language = remember { steamLanguage(Locale.getDefault().language) }
    val state by produceState<TabState>(TabState.Loading, game.id, refresh, AchievementsState.version) {
        // The cache answers when the tab opens; the Refresh button asks the service again.
        value = TabState.Ready(read(core, game, language, force = refresh > 0))
    }
    val memory = remember(game.id) { FocusMemory() }
    when (val current = state) {
        TabState.Loading -> Message(stringResource(R.string.ach_loading))
        is TabState.Ready -> Loaded(host, game, current.view, memory) { refresh++ }
    }
}

/** The reading of the core; a failure of the core is shown as the service being out of reach. */
private suspend fun read(core: CoreProvider, game: GameEntry, language: String, force: Boolean): AchievementsView =
    runCatching { core.call { it.achievements(game.id, language, force) } }.getOrNull()
        ?: AchievementsView(null, AchievementsProblem.OFFLINE, null)

/** A line of text in the middle of the tab. */
@Composable
private fun Message(text: String) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
        Text(text, color = LocalZTheme.current.textSecondary, fontSize = 16.sp)
    }
}

/** The view once read: the set with its header, or the problem with its action. */
@Composable
private fun Loaded(host: PodHost, game: GameEntry, view: AchievementsView, memory: FocusMemory, onRefresh: () -> Unit) {
    val set = view.set
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (set == null) {
            Problem(host, game, view.problem, memory, onRefresh)
        } else {
            SetView(host, game, set, view, memory, onRefresh)
        }
    }
}

/** Why there is no set, in words, with the button that can fix it. */
@Composable
private fun Problem(host: PodHost, game: GameEntry, problem: AchievementsProblem?, memory: FocusMemory, onRefresh: () -> Unit) {
    val steam = game.platformId == STEAM_PLATFORM
    val text = stringResource(problemText(problem, steam))
    Text(text, color = LocalZTheme.current.textPrimary, fontSize = 16.sp)
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        val first = memory.track(KEY_FIRST)
        when {
            problem == AchievementsProblem.NOT_MATCHED -> PadButton(stringResource(R.string.ach_match), { openMatch(host, game) }, first)
            problem == AchievementsProblem.OFFLINE -> PadButton(stringResource(R.string.ach_retry), onRefresh, first)
            problem in ACCOUNT_PROBLEMS && !steam -> PadButton(stringResource(R.string.ach_account), { openAccount(host) }, first)
        }
    }
}

/** The problems that the RetroAchievements account can fix. */
private val ACCOUNT_PROBLEMS = setOf(AchievementsProblem.NO_ACCOUNT, AchievementsProblem.KEY_REFUSED)

/** Focus key of the first button of the tab. */
private const val KEY_FIRST = "ach:first"

/** The text for a problem; Steam games have their own words for a missing account. */
private fun problemText(problem: AchievementsProblem?, steam: Boolean): Int = when (problem) {
    AchievementsProblem.NO_ACCOUNT -> if (steam) R.string.ach_p_no_account_steam else R.string.ach_p_no_account
    AchievementsProblem.KEY_REFUSED -> if (steam) R.string.ach_p_key_refused_steam else R.string.ach_p_key_refused
    AchievementsProblem.UNSUPPORTED -> R.string.ach_p_unsupported
    AchievementsProblem.HASH_FAILED -> R.string.ach_p_hash_failed
    AchievementsProblem.NOT_MATCHED -> R.string.ach_p_not_matched
    AchievementsProblem.PRIVATE_PROFILE -> R.string.ach_p_private
    AchievementsProblem.NO_ACHIEVEMENTS -> R.string.ach_p_none
    AchievementsProblem.OFFLINE, null -> R.string.ach_p_offline
}

/** Opens the screen of the RetroAchievements account. */
private fun openAccount(host: PodHost) = host.navigate(PodRoute(ROUTE_ACCOUNT))

/** Opens the screen that matches [game] by hand. */
private fun openMatch(host: PodHost, game: GameEntry) =
    host.navigate(PodRoute(ROUTE_MATCH, mapOf("gameId" to game.id.toString(), "title" to game.displayTitle)))

/** The header, the buttons and the list of a set. */
@Composable
private fun SetView(host: PodHost, game: GameEntry, set: AchievementSet, view: AchievementsView, memory: FocusMemory, onRefresh: () -> Unit) {
    var show by remember { mutableStateOf(Show.ALL) }
    val theme = LocalZTheme.current
    SetHeader(set)
    if (view.problem == AchievementsProblem.OFFLINE) {
        Text(stringResource(R.string.ach_stale), color = theme.accentStart, fontSize = 13.sp)
    }
    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        PadButton(stringResource(R.string.ach_refresh), onRefresh, memory.track(KEY_FIRST))
        PadButton(stringResource(showLabel(show)), { show = show.next() })
        if (set.source == AchievementSource.RA) {
            PadButton(stringResource(R.string.ach_match), { openMatch(host, game) })
        }
    }
    val shown = remember(set, show) {
        set.achievements.filter { show == Show.ALL || (show == Show.UNLOCKED) == it.unlocked }
    }
    AchievementList(set.source, shown, memory)
}

/** The label of the filter button: what the list shows now. */
private fun showLabel(show: Show): Int = when (show) {
    Show.ALL -> R.string.ach_show_all
    Show.UNLOCKED -> R.string.ach_show_unlocked
    Show.LOCKED -> R.string.ach_show_locked
}

/** The game's name in the service, the count with its percentage, the points and the Hardcore count, over a bar. */
@Composable
private fun SetHeader(set: AchievementSet) {
    val theme = LocalZTheme.current
    val total = set.achievements.size
    val unlocked = set.achievements.count { it.unlocked }
    val hardcore = set.achievements.count { it.hardcore }
    val points = set.achievements.sumOf { it.points.toInt() }
    val earned = set.achievements.filter { it.unlocked }.sumOf { it.points.toInt() }
    val percent = percentOf(unlocked, total)
    Text(set.title, color = theme.textPrimary, fontSize = 19.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    val parts = mutableListOf(stringResource(R.string.ach_progress, unlocked, total, percent))
    if (points > 0) parts += stringResource(R.string.ach_points_of, earned, points)
    if (set.source == AchievementSource.RA) parts += stringResource(R.string.ach_hardcore_count, hardcore)
    Text(parts.joinToString(" · "), color = theme.textSecondary, fontSize = 14.sp)
    Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(theme.textSecondary.copy(alpha = 0.25f))) {
        Box(Modifier.fillMaxWidth(percent / PERCENT_FULL).height(6.dp).background(theme.accentStart))
    }
}

/** The whole of a bar, in percent. */
private const val PERCENT_FULL = 100f

/** The rows; A opens or closes the details of the one under the cursor. */
@Composable
private fun AchievementList(source: AchievementSource, items: List<Achievement>, memory: FocusMemory) {
    var open by remember { mutableStateOf<String?>(null) }
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(items, key = { it.id }) { item ->
            val expanded = open == item.id
            AchievementRow(source, item, expanded, memory.track("ach:" + item.id)) { open = if (expanded) null else item.id }
        }
    }
}

/** One achievement: its icon (grey when locked), title, what to do, points and how it was won. */
@Composable
private fun AchievementRow(source: AchievementSource, item: Achievement, expanded: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val theme = LocalZTheme.current
    val dim = if (item.unlocked) 1f else LOCKED_ALPHA
    PadTile(onClick, modifier.fillMaxWidth()) {
        Row(Modifier.padding(10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            AsyncImage(
                model = if (item.unlocked) item.iconUrl else item.iconLockedUrl.ifEmpty { item.iconUrl },
                contentDescription = null,
                contentScale = ContentScale.Fit,
                modifier = Modifier.size(ICON_SIZE).clip(RoundedCornerShape(8.dp)).alpha(dim),
            )
            Column(Modifier.weight(1f)) {
                Text(item.title, color = theme.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.alpha(dim))
                val lines = if (expanded) Int.MAX_VALUE else 1
                Text(item.description, color = theme.textSecondary, fontSize = 13.sp, maxLines = lines, overflow = TextOverflow.Ellipsis)
                if (expanded) Details(item)
            }
            Column(horizontalAlignment = Alignment.End) {
                if (item.points.toInt() > 0) Text(stringResource(R.string.ach_pts, item.points.toInt()), color = theme.accentStart, fontSize = 14.sp)
                Text(stringResource(stateLabel(source, item)), color = theme.textSecondary, fontSize = 12.sp)
            }
        }
    }
}

/** The label of the state of an achievement: Hardcore or Softcore on RetroAchievements, Unlocked on Steam, or Locked. */
private fun stateLabel(source: AchievementSource, item: Achievement): Int = when {
    !item.unlocked -> R.string.ach_locked
    source == AchievementSource.RA && item.hardcore -> R.string.ach_hardcore
    source == AchievementSource.RA -> R.string.ach_softcore
    else -> R.string.ach_unlocked
}

/** When it was won and how rare it is, under an open row. */
@Composable
private fun Details(item: Achievement) {
    val context = LocalContext.current
    val theme = LocalZTheme.current
    item.unlockedAt?.let {
        val date = DateFormat.getMediumDateFormat(context).format(Date(it * MS))
        Text(stringResource(R.string.ach_unlocked_on, date), color = theme.textSecondary, fontSize = 12.sp)
    }
    item.rarity?.let { Text(stringResource(R.string.ach_rarity, it), color = theme.textSecondary, fontSize = 12.sp) }
}
