package dev.zlauncher.ui.edit

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.GameTextField
import dev.zlauncher.nav.Screen
import dev.zlauncher.ui.common.BackPill
import dev.zlauncher.ui.common.HeaderTitle
import dev.zlauncher.ui.input.GamepadKeyboard
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** Longest title typed: enough for any real name, it only stops the field from running away. */
private const val MAX_TITLE = 120

/** Longest description typed with the keyboard. */
private const val MAX_DESCRIPTION = 4000

/** Lines of the description shown above the keyboard. */
private const val DESCRIPTION_LINES = 4

/** Characters of a long description shown above the keyboard: its end, where the typing is. */
private const val DESCRIPTION_TAIL = 280

/** The shape of the box that shows the text. */
private val TEXT_BOX = RoundedCornerShape(10.dp)

/** The longest text the keyboard takes for [field]. */
internal fun maxTyped(field: GameTextField): Int = when (field) {
    GameTextField.TITLE -> MAX_TITLE
    GameTextField.DESCRIPTION -> MAX_DESCRIPTION
}

/**
 * The title or the description of a game, typed with the gamepad keyboard. Confirming saves it as the user's text, which
 * scraping never replaces; a blank text clears it so the scraped one shows again. Closing the keyboard or B goes back
 * without saving.
 */
@Composable
fun EditTextScreen(app: AppViewModel, screen: Screen.EditGameText) {
    val theme = LocalZTheme.current
    var text by remember(screen) { mutableStateOf(screen.initial) }
    val title = stringResource(if (screen.field == GameTextField.TITLE) R.string.edit_title else R.string.edit_description)
    val save = {
        val back = { app.back(); Unit }
        when (screen.field) {
            GameTextField.TITLE -> app.library.setTitle(screen.game.id, text, back)
            GameTextField.DESCRIPTION -> app.library.setDescription(screen.game.id, text, back)
        }
    }
    Column(
        Modifier.fillMaxSize().background(theme.backgroundBrush()).padding(horizontal = 24.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            BackPill(onClick = { app.back() })
            HeaderTitle(title, Modifier.padding(start = 12.dp))
        }
        TextBox(text, screen.field)
        Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.Center) {
            GamepadKeyboard(
                query = text,
                onQueryChange = { text = it.take(maxTyped(screen.field)) },
                onConfirm = { save() },
                onClose = { app.back() },
            )
        }
    }
}

/** What the box shows of [text]: all of a title, the end of a long description after an ellipsis. */
internal fun shownText(text: String, field: GameTextField): String =
    if (field == GameTextField.DESCRIPTION && text.length > DESCRIPTION_TAIL) "…" + text.takeLast(DESCRIPTION_TAIL) else text

/** The text being typed (a hint when empty): one line for a title, the end of a description. */
@Composable
private fun TextBox(text: String, field: GameTextField) {
    val theme = LocalZTheme.current
    val lines = if (field == GameTextField.TITLE) 1 else DESCRIPTION_LINES
    ZPanel(Modifier.fillMaxWidth().heightIn(min = 52.dp), TEXT_BOX, elevation = 2.dp) {
        Text(
            shownText(text, field).ifEmpty { stringResource(R.string.edit_blank_hint) },
            Modifier.padding(horizontal = 14.dp, vertical = 14.dp),
            color = if (text.isEmpty()) theme.textSecondary else theme.textPrimary,
            fontSize = 16.sp,
            maxLines = lines,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
