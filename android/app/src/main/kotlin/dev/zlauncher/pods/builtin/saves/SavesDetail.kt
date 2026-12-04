package dev.zlauncher.pods.builtin.saves

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.core.nativecore.savesShownVersions
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.theme.LocalZTheme

/** A line of the list: a save in the emulator the vault has no copy of, or a version. */
private sealed interface DetailLine {
    /** Focus key of the line. */
    val key: String

    /** What [scope] holds now, when no version is it. */
    data class Current(
        /** The place. */
        val scope: SaveScope,
    ) : DetailLine {
        override val key get() = "now:" + scope.scope.emulator + "/" + scope.scope.location
    }

    /** A version. */
    data class Version(
        /** The version and its place. */
        val entry: TimelineEntry,
    ) : DetailLine {
        override val key get() = "v:" + entry.version.id
    }
}

/**
 * The saves of one game: what each place holds now when the vault has no copy of it, the latest versions with the
 * active one marked, and the buttons that copy, import and export. [header] names the game and gets the way back
 * ([back]); `null` in the game's own sheet. Every line opens a dialog: nothing is copied or replaced by one press.
 */
@Composable
internal fun SaveDetail(state: SavesState, header: SavesTitle?, back: () -> Unit = { state.back() }) {
    val data = state.game ?: return
    val scopes = visibleScopes(data.scopes)
    val all = timeline(scopes)
    val shown = if (state.allVersions) all else all.take(remember { savesShownVersions().toInt() })
    val lines = scopes.filter { readable(it) && it.active == null }.map(DetailLine::Current) + shown.map(DetailLine::Version)
    val memory = remember(state.selected) { FocusMemory() }
    val list = rememberLazyListState()
    val saveNow = remember { FocusRequester() }
    // The geometric search loses the focus on its way into a lazy list: the neighbours name the line to go to.
    val entry = { memory.entryOf(list.layoutInfo.visibleItemsInfo.mapNotNull { lines.getOrNull(it.index)?.key }) }
    val fromAbove = Modifier.focusProperties { down = entry() }
    val fromBelow = Modifier.focusProperties { up = entry() }
    LaunchedEffect(state.selected, state.dialog == null, lines.isEmpty()) {
        if (state.dialog != null || memory.restoreSoon()) return@LaunchedEffect
        lines.firstOrNull()?.let { memory.requesterOf(it.key).requestSoon() } ?: saveNow.requestSoon()
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val blocked = data.emulators.filter { e -> scopes.any { it.scope.emulator == e.id && it.unreachable != null } }
        header?.let { DetailHeader(it, back, if (blocked.isEmpty()) fromAbove else Modifier) }
        blocked.forEachIndexed { i, e ->
            val text = e.name + " · " + stringResource(R.string.saves_unreachable_title)
            val last = if (i == blocked.lastIndex) fromAbove else Modifier
            NoticeLine(text, { state.dialog = SavesDialog.Unreachable(e) }, last.fillMaxWidth())
        }
        Box(Modifier.fillMaxWidth().weight(1f)) { Lines(state, lines, memory, list, scopes.isEmpty()) }
        Actions(state, scopes.size, all.size, saveNow, fromBelow)
    }
}

/** The way back and the title of the game. */
@Composable
private fun DetailHeader(game: SavesTitle, back: () -> Unit, intoList: Modifier) {
    val theme = LocalZTheme.current
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        IconTile(Icons.AutoMirrored.Rounded.ArrowBack, stringResource(R.string.saves_close), back, intoList)
        Column(Modifier.weight(1f)) {
            Text(
                game.title, color = theme.textPrimary, fontSize = 18.sp, fontWeight = FontWeight.Bold,
                maxLines = 1, overflow = TextOverflow.Ellipsis,
            )
            Text(game.console, color = theme.textSecondary, fontSize = 12.sp, maxLines = 1)
        }
    }
}

/** The lines, or why there is none. */
@Composable
private fun Lines(state: SavesState, lines: List<DetailLine>, memory: FocusMemory, list: LazyListState, noPlace: Boolean) {
    if (lines.isEmpty()) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            val text = if (noPlace) R.string.saves_none_for_game else R.string.saves_card_none
            Text(stringResource(text), color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize(), list, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(lines, key = { it.key }) { line ->
            val tracked = Modifier.fillMaxWidth().then(memory.track(line.key))
            when (line) {
                is DetailLine.Current -> CurrentRow(line.scope, tracked) { state.dialog = SavesDialog.Current(line.scope.scope) }
                is DetailLine.Version -> VersionRow(line.entry, tracked) {
                    state.dialog = SavesDialog.Version(line.entry.scope.scope, line.entry.version.id)
                }
            }
        }
    }
}

/** A save the emulator holds and the vault has no copy of: when it last changed and how big. */
@Composable
private fun CurrentRow(scope: SaveScope, modifier: Modifier, onClick: () -> Unit) {
    val theme = LocalZTheme.current
    val changed = scope.files.maxOf { it.mtimeMs } / MS_PER_SECOND
    PadTile(onClick, modifier) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
            val head = stringResource(R.string.saves_current) + " · " + formatMoment(changed)
            Text(head, color = theme.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val why = stringResource(if (scope.versions.isEmpty()) R.string.saves_current_no_copy else R.string.saves_current_changed)
            val place = scopeName(scope) + " · " + formatSize(scope.bytes.toLong()) + " · " + why
            Text(place, color = theme.accentStart, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A version: when and why it was taken, of which place, how big, and whether it is the active save. */
@Composable
private fun VersionRow(entry: TimelineEntry, modifier: Modifier, onClick: () -> Unit) {
    val theme = LocalZTheme.current
    val v = entry.version
    val active = entry.scope.active == v.id
    PadTile(onClick, modifier) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)) {
            val pin = if (v.pinned) " · " + stringResource(R.string.saves_pinned) else ""
            val activeLabel = stringResource(R.string.saves_active)
            val head = buildAnnotatedString {
                if (active) withStyle(SpanStyle(color = theme.accentStart)) { append("● $activeLabel · ") }
                append(formatMoment(v.createdAt) + " · ")
                append(stringResource(reasonRes(v.reason)) + pin + (v.label?.let { " · $it" } ?: ""))
            }
            Text(head, color = theme.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val place = scopeName(entry.scope) + " · " + formatSize(v.size.toLong())
            Text(place, color = theme.textSecondary, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** Milliseconds in a second. */
private const val MS_PER_SECOND = 1000L

/** Save now, import, export and the rest of the versions; up from any of them goes into the list. */
@Composable
private fun Actions(state: SavesState, places: Int, versions: Int, saveNow: FocusRequester, intoList: Modifier) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        CompactButton(stringResource(R.string.saves_save_now), { state.saveNow() }, intoList.focusRequester(saveNow))
        if (places > 0) {
            CompactButton(stringResource(R.string.saves_import), { choose(state, importing = true) }, intoList)
            CompactButton(stringResource(R.string.saves_export), { choose(state, importing = false) }, intoList)
        }
        if (versions > savesShownVersions().toInt()) {
            val label = if (state.allVersions) stringResource(R.string.saves_show_less) else stringResource(R.string.saves_show_all, versions)
            CompactButton(label, { state.allVersions = !state.allVersions }, intoList)
        }
    }
}

/** Goes straight on when the game saves in one place, else asks which. */
private fun choose(state: SavesState, importing: Boolean) {
    val only = visibleScopes(state.game?.scopes.orEmpty()).singleOrNull()
    if (only != null) pickScope(state, only, importing) else state.dialog = SavesDialog.PickScope(importing)
}
