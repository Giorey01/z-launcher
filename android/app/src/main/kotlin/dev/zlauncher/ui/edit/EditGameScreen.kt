package dev.zlauncher.ui.edit

import dev.zlauncher.ui.pad.StickScrollTarget
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ArtChoice
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GameDetails
import dev.zlauncher.core.nativecore.MediaKind
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.GameTextField
import dev.zlauncher.nav.Screen
import dev.zlauncher.ui.common.BackPill
import dev.zlauncher.ui.common.HeaderTitle
import dev.zlauncher.ui.pad.FocusMemory
import dev.zlauncher.ui.pad.FocusRestorer
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.theme.LocalZTheme

/** The kinds of art the user picks here, in the order of the screen. */
internal val EDITED_ART = listOf(MediaKind.ICON, MediaKind.HERO, MediaKind.LOGO)

/** Lines of the description shown on its row. */
private const val DESCRIPTION_PREVIEW_LINES = 3

/** Focus key of the title row, the first stop of the screen. */
internal const val TITLE_KEY = "edit:title"

/** Focus key of the description row. */
private const val DESCRIPTION_KEY = "edit:description"

/** What the screen shows: the game's details and the art it can pick, per kind. */
private data class EditData(
    /** Details with the user's overrides. */
    val details: GameDetails,
    /** The files each kind can show, the one shown first. */
    val choices: Map<MediaKind, List<ArtChoice>>,
)

/**
 * The data of a game the user can change (RF-20, RF-22): the title and the description, typed with the gamepad keyboard,
 * and the cover, the hero and the logo, picked among the files the launcher has. A on a text opens the keyboard, Y on a
 * text the user wrote goes back to the scraped one; A on a picture shows it, Y on the row goes back to the automatic
 * choice. What the user sets here is protected: imports and scraping never replace it. B goes back.
 */
@Composable
fun EditGameScreen(app: AppViewModel, screen: Screen.EditGame) {
    val game = screen.game
    var tick by remember { mutableIntStateOf(0) }
    val data by produceState<EditData?>(null, game.id, tick, app.resumeTick) {
        value = try {
            app.zl.core.call { core ->
                EditData(core.gameDetails(game.id), EDITED_ART.associateWith { core.gameArtChoices(game.id, it) })
            }
        } catch (e: CoreException) {
            app.message = e.toMessage()
            null
        }
    }
    val memory = app.memory("edit:" + game.id)
    val reload = { tick++; Unit }
    Column(
        Modifier.fillMaxSize().background(LocalZTheme.current.backgroundBrush()).systemBarsPadding().padding(horizontal = 24.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            BackPill(onClick = { app.back() })
            HeaderTitle(stringResource(R.string.edit_game_title, data?.details?.displayTitle ?: game.displayTitle), Modifier.padding(start = 12.dp))
        }
        data?.let { EditBody(app, screen, it, memory, reload) }
    }
    FocusRestorer(memory, app.resumeTick, data != null, TITLE_KEY)
}

/** The rows: the two texts, then one row of pictures per kind of art. */
@Composable
private fun EditBody(app: AppViewModel, screen: Screen.EditGame, data: EditData, memory: FocusMemory, reload: () -> Unit) {
    val d = data.details
    val scroll = rememberScrollState()
    StickScrollTarget(scroll)
    Column(Modifier.fillMaxWidth().verticalScroll(scroll), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        TextRow(
            stringResource(R.string.edit_title), d.displayTitle, d.titleCustom, 1, memory.track(TITLE_KEY),
            open = { app.open(Screen.EditGameText(screen.game, GameTextField.TITLE, d.displayTitle)) },
            reset = { app.library.setTitle(d.id, null, reload) },
        )
        TextRow(
            stringResource(R.string.edit_description), d.description?.trim()?.ifEmpty { null } ?: stringResource(R.string.info_no_description),
            d.descriptionCustom, DESCRIPTION_PREVIEW_LINES, memory.track(DESCRIPTION_KEY),
            open = { app.open(Screen.EditGameText(screen.game, GameTextField.DESCRIPTION, d.description.orEmpty())) },
            reset = { app.library.setDescription(d.id, null, reload) },
        )
        for (kind in EDITED_ART) {
            ArtRow(kind, data.choices[kind].orEmpty(), memory) { path -> app.library.setArt(d.id, kind, path, reload) }
        }
    }
}

/** A text of the game with its label; "yours" marks the user's text, which Y clears. */
@Composable
private fun TextRow(
    label: String,
    value: String,
    custom: Boolean,
    lines: Int,
    modifier: Modifier,
    open: () -> Unit,
    reset: () -> Unit,
) {
    val theme = LocalZTheme.current
    PadTile(open, modifier.fillMaxWidth(), onSecondary = reset.takeIf { custom }) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(label, color = theme.textSecondary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
                if (custom) Text(stringResource(R.string.edit_custom_reset), color = theme.accentStart, fontSize = 13.sp)
            }
            Text(value, color = theme.textPrimary, fontSize = 16.sp, maxLines = lines, overflow = TextOverflow.Ellipsis)
        }
    }
}
