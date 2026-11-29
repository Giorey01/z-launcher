package dev.zlauncher.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.ZLauncherApp
import dev.zlauncher.core.nativecore.FolderArt
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.IconStyle
import dev.zlauncher.core.nativecore.OverlayArt
import dev.zlauncher.core.nativecore.PlatformEntry
import dev.zlauncher.nav.TileMark
import dev.zlauncher.pods.LeadTileSlotItem
import dev.zlauncher.ui.art.ArtImage
import dev.zlauncher.ui.art.CoverArt
import dev.zlauncher.ui.art.GreyMatrix
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pad.TileSurface
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZTheme

/** Where the cursor box sits relative to a platform cell: inset by this much of the cell. */
private val PLATFORM_CURSOR = (-11).dp

/** Where the cursor box sits relative to a game cell. */
private val GAME_CURSOR = (-6).dp

/** Fraction of a cell the platform icon takes (the rest is room for the cursor). */
private const val PLATFORM_ICON_FRACTION = 0.82f

/** Fraction of a cell the game cover takes. */
private const val GAME_COVER_FRACTION = 0.78f

/** The art of one platform folder, loaded through the core (cached per theme). */
@Composable
private fun rememberPlatformArt(id: String, theme: ZTheme): FolderArt? {
    val art = (LocalContext.current.applicationContext as ZLauncherApp).art
    return produceState<FolderArt?>(null, id, theme.revision) { value = art.platform(id) }.value
}

/** The cover mask and overlay of one platform, loaded through the core (cached per theme). */
@Composable
fun rememberOverlay(platformId: String, theme: ZTheme): OverlayArt? {
    val art = (LocalContext.current.applicationContext as ZLauncherApp).art
    return produceState<OverlayArt?>(null, platformId, theme.revision) { value = art.overlay(platformId) }.value
}

/**
 * The folder of one platform: the icon from the theme's Smart Folder pack (animated GIF/WebP supported), with
 * no text label. In the ACCENT icon style the unfocused icons are grey and the focused one has its colours;
 * FLAT draws them in one colour. A platform without art shows its name on a card.
 */
@Composable
fun PlatformTile(
    platform: PlatformEntry,
    onOpen: () -> Unit,
    modifier: Modifier = Modifier,
    onFocused: () -> Unit = {},
    onMenu: (() -> Unit)? = null,
) {
    val theme = LocalZTheme.current
    val art = rememberPlatformArt(platform.id, theme)
    val shape = RoundedCornerShape(theme.settings.iconRoundness.dpPercent())
    PadTile(
        onOpen,
        modifier.fillMaxWidth().aspectRatio(1f),
        onSecondary = onMenu,
        shape = shape,
        surface = TileSurface.NONE,
        cursorOutset = PLATFORM_CURSOR,
        onFocused = onFocused
    ) { focused ->
        val icon = art?.icon
        Box(Modifier.align(Alignment.Center).fillMaxSize(PLATFORM_ICON_FRACTION)) {
            val filter = if (theme.settings.iconStyle == IconStyle.ACCENT && !focused) GreyMatrix else null
            if (icon != null) {
                ArtImage(icon, Modifier.fillMaxSize(), colorFilter = filter)
            } else {
                NameCard(platform.name)
            }
        }
    }
}

/** Maximum corner roundness fraction allowed by [RoundedCornerShape]. */
private const val MAX_ROUNDNESS_FRACTION = 0.5f

/** One hundred, for percentages. */
private const val PERCENT = 100

/** Rounds a 0 to 0.5 roundness to the percent of a side that [RoundedCornerShape] takes. */
private fun Float.dpPercent(): Int = (coerceIn(0f, MAX_ROUNDNESS_FRACTION) * PERCENT).toInt()

/** The name of a platform on a card: what is drawn when the theme has no icon for it. */
@Composable
private fun BoxScope.NameCard(name: String) {
    val theme = LocalZTheme.current
    val cardShape = RoundedCornerShape(16.dp)
    Box(
        Modifier
            .fillMaxSize()
            .clip(cardShape)
            .background(theme.cardBrush())
            .border(1.dp, theme.tileBorder, cardShape),
        contentAlignment = Alignment.Center
    ) {
        Text(
            name,
            Modifier.padding(8.dp),
            color = theme.textPrimary,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis
        )
    }
}

/**
 * A game in the grid: its cover, cut and framed by the platform's icon overlay; the Y button opens the
 * menu through [onMenu]. A game without a cover shows its title; [badge] is the short text of a Pod (RF-79).
 */
@Composable
fun GameTile(
    game: GameEntry,
    badge: String?,
    onLaunch: () -> Unit,
    onMenu: () -> Unit,
    modifier: Modifier = Modifier,
    onFocused: () -> Unit = {},
    mark: TileMark = TileMark.NONE,
) {
    val theme = LocalZTheme.current
    val overlay = rememberOverlay(game.platformId, theme)
    PadTile(
        onLaunch,
        modifier.fillMaxWidth().aspectRatio(1f),
        onSecondary = onMenu,
        surface = TileSurface.NONE,
        cursorOutset = GAME_CURSOR,
        onFocused = onFocused
    ) { focused ->
        CoverArt(
            cover = game.icon,
            overlay = overlay,
            roundness = theme.settings.iconRoundness,
            modifier = Modifier.align(Alignment.Center).fillMaxSize(GAME_COVER_FRACTION),
            colorFilter = if (theme.settings.iconStyle == IconStyle.ACCENT && !focused) GreyMatrix else null,
        ) { TitleFallback(game.displayTitle) }
        badge?.let { PodBadge(it) }
        if (mark != TileMark.NONE) MarkBadge(mark)
    }
}

/** Opacity of the background of a Pod's badge on a cover. */
private const val BADGE_ALPHA = 0.65f

/** A Pod's short text at the bottom right of the cover, on a dark pill so it reads on any art. */
@Composable
private fun BoxScope.PodBadge(text: String) {
    Box(Modifier.align(Alignment.Center).fillMaxSize(GAME_COVER_FRACTION), contentAlignment = Alignment.BottomEnd) {
        Text(
            text,
            Modifier.padding(4.dp).background(Color.Black.copy(alpha = BADGE_ALPHA), RoundedCornerShape(50)).padding(horizontal = 6.dp, vertical = 1.dp),
            color = Color.White,
            fontSize = 10.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
    }
}

/** Side of the check that marks a selected game. */
private val MARK_SIZE = 26.dp

/** What marks a tile: a check on a selected game, an accent frame around the one picked up. */
@Composable
private fun BoxScope.MarkBadge(mark: TileMark) {
    val theme = LocalZTheme.current
    val shape = RoundedCornerShape(theme.settings.iconRoundness.dpPercent())
    if (mark == TileMark.GRABBED) {
        Box(Modifier.align(Alignment.Center).fillMaxSize(GAME_COVER_FRACTION).border(3.dp, theme.accentStart, shape))
        return
    }
    Box(
        Modifier.align(Alignment.TopEnd).padding(top = 10.dp, end = 10.dp).size(MARK_SIZE).clip(CircleShape).background(theme.accentStart),
        contentAlignment = Alignment.Center,
    ) {
        Icon(Icons.Rounded.Check, null, Modifier.size(MARK_SIZE - 8.dp), tint = Color.White)
    }
}

/** The title of a game on a card, for games without a cover. */
@Composable
private fun TitleFallback(title: String) {
    val theme = LocalZTheme.current
    val shape = RoundedCornerShape(theme.settings.iconRoundness.dpPercent())
    Box(
        Modifier
            .fillMaxSize()
            .clip(shape)
            .background(theme.cardBrush())
            .border(1.5.dp, Color.White.copy(alpha = 0.3f), shape),
        contentAlignment = Alignment.Center
    ) {
        Text(
            title,
            Modifier.padding(6.dp),
            color = theme.textPrimary,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
            textAlign = TextAlign.Center,
            maxLines = 4,
            overflow = TextOverflow.Ellipsis
        )
    }
}

/** An empty slot of the grid: a faint rounded outline where no game is. */
@Composable
fun EmptySlot(modifier: Modifier = Modifier) {
    val shape = RoundedCornerShape(LocalZTheme.current.settings.iconRoundness.dpPercent())
    Box(modifier.fillMaxWidth().aspectRatio(1f), contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .fillMaxSize(GAME_COVER_FRACTION)
                .clip(shape)
                .background(Color.Black.copy(alpha = 0.22f))
                .border(2.5.dp, Color.Black.copy(alpha = 0.35f), shape)
        )
    }
}

/** A lead tile declared by a Pod slot (e.g. '+' action tile) appearing in the platform grid. */
@Composable
fun LeadTile(
    item: LeadTileSlotItem,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onFocused: () -> Unit = {},
) {
    val theme = LocalZTheme.current
    val shape = RoundedCornerShape(theme.settings.iconRoundness.dpPercent())
    PadTile(
        onClick,
        modifier.fillMaxWidth().aspectRatio(1f),
        surface = TileSurface.NONE,
        cursorOutset = GAME_CURSOR,
        onFocused = onFocused,
    ) {
        Box(
            Modifier
                // Centred like a game cover, so the cursor (drawn on the whole tile) frames it the same way.
                .align(Alignment.Center)
                .fillMaxSize(GAME_COVER_FRACTION)
                .clip(shape)
                .background(theme.cardBrush())
                .border(1.5.dp, theme.tileBorder, shape),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier.padding(8.dp),
                verticalArrangement = androidx.compose.foundation.layout.Arrangement.Center,
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Icon(
                    item.icon,
                    contentDescription = item.label,
                    tint = theme.accentStart,
                    modifier = Modifier.size(32.dp),
                )
                Text(
                    item.label,
                    Modifier.padding(top = 4.dp),
                    color = theme.textPrimary,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Medium,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
