package dev.zlauncher.overlay

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.WallpaperScreen

/** Narrowest a card of the dashboard may get; the grid fits as many columns as there is room for. */
private val MIN_CELL_WIDTH = 260.dp

/** Space around the dashboard and between its parts. */
private val GAP = 16.dp

/**
 * What the free display of a dual-screen handheld shows while a game runs (`docs/spec/overlay.md` §4): the game, then the
 * compact view of every overlay that is on; A or a tap opens the expanded view of one, B comes back. The pad only
 * moves here while the surface has the focus; until then the dashboard is for touch.
 */
@Composable
fun OverlayDashboard(app: AppViewModel) {
    val surface = app.overlays.secondScreen
    val content = surface.data
    val theme = LocalZTheme.current
    val first = remember { FocusRequester() }
    val expanded = surface.expandedKey?.let { key -> content.overlays.firstOrNull { it.key == key } }
    LaunchedEffect(surface.focused, expanded) {
        if (surface.focused) runCatching { first.requestFocus() }
    }
    WallpaperScreen(theme.wallpaperMain) {
        CompositionLocalProvider(LocalOverlaySurface provides SurfaceKind.SECOND_SCREEN) {
            Column(Modifier.fillMaxSize().padding(GAP)) {
                Text(
                    content.session?.game?.displayTitle.orEmpty(),
                    color = theme.textPrimary,
                    fontSize = TITLE_SP.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                )
                Spacer(Modifier.height(GAP))
                if (expanded != null) {
                    ExpandedPage(app, expanded, first)
                } else {
                    CompactGrid(content, first, surface::expand)
                }
            }
        }
    }
}

/** The compact views, as many columns as fit; the first card takes the focus when the dashboard is given it. */
@Composable
private fun CompactGrid(content: OverlayContent, first: FocusRequester, onOpen: (String) -> Unit) {
    LazyVerticalGrid(
        GridCells.Adaptive(MIN_CELL_WIDTH),
        Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(GAP),
        horizontalArrangement = Arrangement.spacedBy(GAP),
    ) {
        items(content.overlays, key = { it.key }) { overlay ->
            val modifier = if (overlay == content.overlays.first()) Modifier.focusRequester(first) else Modifier
            OverlayCard(overlay, content, { onOpen(overlay.key) }, modifier)
        }
    }
}

/** The expanded view of one overlay, under a button that goes back to the compact views. */
@Composable
private fun ExpandedPage(app: AppViewModel, overlay: ActiveOverlay, back: FocusRequester) {
    val surface = app.overlays.secondScreen
    Column(Modifier.fillMaxSize()) {
        PadButton(stringResource(R.string.overlay_back), surface::collapse, Modifier.focusRequester(back))
        Spacer(Modifier.height(GAP))
        Box(Modifier.fillMaxWidth().weight(1f)) {
            OverlayExpanded(app, overlay, surface.data, Modifier.fillMaxSize())
        }
    }
}

/** Size of the game's title at the top, in sp. */
private const val TITLE_SP = 22
