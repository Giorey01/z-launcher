package dev.zlauncher.pods.builtin.captures

import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.PlayCircle
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.Capture
import dev.zlauncher.core.nativecore.CaptureKind
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.MediaKind
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.builtin.builtinServices
import dev.zlauncher.ui.art.ArtImage
import dev.zlauncher.ui.info.TrailerPlayer
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.TileSurface
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/** Width over height of a thumbnail. */
private const val WIDE = 16f / 9f

/** Thumbnails per row. */
private const val COLUMNS = 3

/** Which captures the tab shows. */
internal enum class CaptureFilter {
    /** Every capture. */
    ALL,

    /** The screenshots. */
    SCREENSHOTS,

    /** The videos. */
    VIDEOS,

    /** The marked ones. */
    FAVORITES,
}

/** The next filter in the cycle All, Screenshots, Videos, Favourites. */
internal fun CaptureFilter.next(): CaptureFilter = CaptureFilter.entries[(ordinal + 1) % CaptureFilter.entries.size]

/** The captures of [all] that [filter] keeps. */
internal fun filtered(all: List<Capture>, filter: CaptureFilter): List<Capture> = when (filter) {
    CaptureFilter.ALL -> all
    CaptureFilter.SCREENSHOTS -> all.filter { it.kind == CaptureKind.SCREENSHOT }
    CaptureFilter.VIDEOS -> all.filter { it.kind == CaptureKind.VIDEO }
    CaptureFilter.FAVORITES -> all.filter { it.favorite }
}

/** The label of [filter]. */
@Composable
internal fun filterLabel(filter: CaptureFilter): String = stringResource(
    when (filter) {
        CaptureFilter.ALL -> R.string.cap_filter_all
        CaptureFilter.SCREENSHOTS -> R.string.cap_filter_shots
        CaptureFilter.VIDEOS -> R.string.cap_filter_videos
        CaptureFilter.FAVORITES -> R.string.cap_filter_favorites
    },
)

/** Scans the capture folders, then reads the captures of [game]; `null` when the core failed. */
private suspend fun read(core: CoreProvider, game: GameEntry): List<Capture>? = runCatching {
    core.call {
        it.scanCaptures(emptyList())
        it.captures(game.id)
    }
}.getOrNull()

/**
 * The Captures tab of a game (RF-66): its screenshots and videos, newest first, after a scan of the capture folders.
 * The first button cycles the filter; A on a thumbnail opens it, Y marks it.
 */
@Composable
fun CapturesTab(host: PodHost, game: GameEntry) {
    val core = LocalContext.current.builtinServices().core
    var tick by remember { mutableIntStateOf(0) }
    val all by produceState<List<Capture>?>(null, game.id, tick) { value = read(core, game) ?: emptyList() }
    var filter by remember { mutableStateOf(CaptureFilter.ALL) }
    var open by remember { mutableStateOf<Capture?>(null) }
    val scope = rememberCoroutineScope()
    val list = all ?: return Note(stringResource(R.string.cap_loading))
    val shown = filtered(list, filter)
    val change: (suspend () -> Unit) -> Unit = { block -> scope.launch { runCatching { block() }; tick++ } }
    open?.let { capture ->
        Viewer(host, game.id, capture, core, change) { open = null }
        return
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        PadButton(stringResource(R.string.cap_filter, filterLabel(filter)), { filter = filter.next() })
        if (shown.isEmpty()) {
            Note(stringResource(if (list.isEmpty()) R.string.cap_none else R.string.cap_none_filter))
            return@Column
        }
        LazyVerticalGrid(GridCells.Fixed(COLUMNS), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(shown, key = { it.path }) { capture ->
                Thumb(capture, { open = capture }, { change { core.call { it.setCaptureFavorite(capture.path, !capture.favorite) } } })
            }
        }
    }
}

/** A line of text in the tab. */
@Composable
internal fun Note(text: String) {
    Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
        Text(text, color = LocalZTheme.current.textSecondary, fontSize = 16.sp)
    }
}

/** One thumbnail: the picture (a video shows a play mark), a star when marked. */
@Composable
internal fun Thumb(capture: Capture, onOpen: () -> Unit, onMark: () -> Unit, modifier: Modifier = Modifier.fillMaxWidth()) {
    PadTile(onOpen, modifier.aspectRatio(WIDE), onSecondary = onMark, surface = TileSurface.NONE) {
        Box(Modifier.fillMaxSize().clip(RoundedCornerShape(10.dp)).background(Color.Black)) {
            if (capture.kind == CaptureKind.SCREENSHOT) ArtImage(capture.path, Modifier.fillMaxSize(), ContentScale.Crop)
            if (capture.kind == CaptureKind.VIDEO) {
                Icon(Icons.Rounded.PlayCircle, null, Modifier.align(Alignment.Center), tint = Color.White)
            }
            if (capture.favorite) Icon(Icons.Rounded.Star, null, Modifier.align(Alignment.TopEnd).padding(6.dp), tint = Color(0xFFFFC107))
        }
    }
}

/**
 * One capture full size: the picture, or the video with sound and controls. Under it the actions: make it the background
 * of game [gameId] (screenshots of a game), mark it, share it, save a copy, delete it (a second press confirms). B goes back to the thumbnails.
 */
@Composable
internal fun Viewer(host: PodHost, gameId: Long?, capture: Capture, core: CoreProvider, change: (suspend () -> Unit) -> Unit, onClose: () -> Unit) {
    BackHandler(onBack = onClose)
    var confirming by remember(capture.path) { mutableStateOf(false) }
    val heroDone = stringResource(R.string.cap_hero_done)
    val context = LocalContext.current
    val exported = stringResource(R.string.cap_exported)
    val exportFailed = stringResource(R.string.cap_export_failed)
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument(mimeOf(capture))) { uri ->
        if (uri != null) host.toast(if (exportCapture(context.contentResolver, capture, uri)) exported else exportFailed)
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(Color.Black)) {
            when (capture.kind) {
                CaptureKind.SCREENSHOT -> ArtImage(capture.path, Modifier.fillMaxSize(), ContentScale.Fit)
                CaptureKind.VIDEO -> TrailerPlayer(capture.path, sound = true, controls = true, modifier = Modifier.fillMaxSize())
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            if (capture.kind == CaptureKind.SCREENSHOT && gameId != null) {
                PadButton(stringResource(R.string.cap_as_hero), {
                    change { core.call { it.setGameArt(gameId, MediaKind.HERO, capture.path) } }
                    host.toast(heroDone)
                })
            }
            PadButton(stringResource(if (capture.favorite) R.string.cap_unmark else R.string.cap_mark), {
                change { core.call { it.setCaptureFavorite(capture.path, !capture.favorite) } }
                onClose()
            })
            PadButton(stringResource(R.string.cap_share), { shareCapture(context, capture) })
            PadButton(stringResource(R.string.cap_export), { export.launch(exportName(capture)) })
            PadButton(stringResource(if (confirming) R.string.cap_delete_confirm else R.string.cap_delete), {
                if (!confirming) {
                    confirming = true
                } else {
                    change { core.call { it.deleteCapture(capture.path) } }
                    onClose()
                }
            })
        }
    }
}
