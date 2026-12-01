package dev.zlauncher.ui.edit

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ArtChoice
import dev.zlauncher.core.nativecore.MediaKind
import dev.zlauncher.core.nativecore.MediaSource
import dev.zlauncher.ui.art.ArtImage
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.TileSurface
import dev.zlauncher.ui.theme.LocalZTheme

/** Height of a picture of the row. */
private val THUMB_HEIGHT = 92.dp

/** Shape of a picture. */
private val THUMB_SHAPE = RoundedCornerShape(10.dp)

/** Width over height of a hero picture. */
private const val WIDE = 16f / 9f

/** Width over height of a logo picture. */
private const val LOGO = 2f

/** Focus key of the picture at [index] of the [kind] row (the automatic tile is index 0). */
internal fun artKey(kind: MediaKind, index: Int): String = "edit:art:" + kind.name + ":" + index

/** Width over height of the pictures of [kind]. */
internal fun aspectOf(kind: MediaKind): Float = when (kind) {
    MediaKind.HERO -> WIDE
    MediaKind.LOGO -> LOGO
    else -> 1f
}

/** The label of the row of [kind]. */
@Composable
private fun kindLabel(kind: MediaKind): String = stringResource(
    when (kind) {
        MediaKind.HERO -> R.string.edit_art_hero
        MediaKind.LOGO -> R.string.edit_art_logo
        else -> R.string.edit_art_cover
    },
)

/** The translated name of where a file comes from. */
@Composable
internal fun sourceLabel(source: MediaSource): String = stringResource(
    when (source) {
        MediaSource.COCOON -> R.string.media_source_cocoon
        MediaSource.ESDE -> R.string.media_source_esde
        MediaSource.USER -> R.string.media_source_user
        MediaSource.STEAM_GRID_DB -> R.string.media_source_sgdb
        MediaSource.STEAM -> R.string.media_source_steam
        MediaSource.SCREEN_SCRAPER -> R.string.media_source_screenscraper
        MediaSource.ESHOP -> R.string.media_source_eshop
        MediaSource.THUMBNAILS -> R.string.media_source_thumbnails
    },
)

/**
 * One kind of art: an "Automatic" tile first (the launcher's own choice, A clears the user's), then every file the game
 * has for it, the one shown framed in the accent. A on a file makes it the user's choice.
 */
@Composable
fun ArtRow(kind: MediaKind, choices: List<ArtChoice>, memory: FocusMemory, onPick: (String?) -> Unit) {
    val theme = LocalZTheme.current
    val chosen = choices.any { it.chosen }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(kindLabel(kind), color = theme.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
        if (choices.isEmpty()) {
            Text(stringResource(R.string.edit_art_none), color = theme.textSecondary, fontSize = 14.sp)
            return@Column
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            item(key = "auto") { AutoTile(!chosen, memory.track(artKey(kind, 0))) { onPick(null) } }
            items(choices.size, key = { choices[it].path }) { i ->
                val choice = choices[i]
                ArtTile(choice, aspectOf(kind), memory.track(artKey(kind, i + 1))) { onPick(choice.path) }
            }
        }
    }
}

/** The tile that gives the choice back to the launcher; framed when no file is the user's. */
@Composable
private fun AutoTile(active: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val theme = LocalZTheme.current
    PadTile(onClick, modifier.height(THUMB_HEIGHT).aspectRatio(1f)) {
        Box(Modifier.fillMaxSize().then(frame(active)).padding(8.dp), contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.edit_art_auto), color = theme.textPrimary, fontSize = 14.sp, textAlign = TextAlign.Center)
        }
    }
}

/** A file of the game, with where it comes from; framed when it is the one shown. */
@Composable
private fun ArtTile(choice: ArtChoice, aspect: Float, modifier: Modifier, onClick: () -> Unit) {
    PadTile(onClick, modifier.height(THUMB_HEIGHT).aspectRatio(aspect), surface = TileSurface.NONE) {
        ArtImage(choice.path, Modifier.fillMaxSize().clip(THUMB_SHAPE).then(frame(choice.shown)), ContentScale.Fit)
        Text(
            sourceLabel(choice.source),
            Modifier.align(Alignment.BottomStart).padding(4.dp).background(Color.Black.copy(alpha = 0.6f), THUMB_SHAPE)
                .padding(horizontal = 6.dp, vertical = 2.dp),
            color = Color.White,
            fontSize = 11.sp,
            maxLines = 1,
        )
    }
}

/** The accent frame of the picture that is shown now. */
@Composable
private fun frame(on: Boolean): Modifier {
    if (!on) return Modifier
    return Modifier.border(3.dp, LocalZTheme.current.accentStart, THUMB_SHAPE)
}
