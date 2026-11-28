package dev.zlauncher.ui.menus

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.MusicOff
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.JingleTarget
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Whose jingle the user is picking. */
internal enum class JingleScope {
    /** The one game. */
    GAME,

    /** Every game of its console. */
    CONSOLE,
}

/** The jingle target of [game] for [scope]. */
private fun targetOf(game: GameEntry, scope: JingleScope): JingleTarget =
    if (scope == JingleScope.GAME) JingleTarget.Game(game.id) else JingleTarget.Platform(game.platformId)

/** The file name the system shows for [uri], to keep its extension; the core decides by it which files are audio. */
private fun displayName(context: Context, uri: Uri): String =
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
        if (c.moveToFirst()) c.getString(0) else null
    } ?: uri.lastPathSegment.orEmpty()

/** Copies the picked file to the cache under its own extension (the core reads paths); `null` when it cannot be read. */
private suspend fun copyToCache(context: Context, uri: Uri): File? = withContext(Dispatchers.IO) {
    val ext = displayName(context, uri).substringAfterLast('.', "")
    val file = File(context.cacheDir, "jingle-pick.$ext")
    runCatching {
        context.contentResolver.openInputStream(uri)?.use { input -> file.outputStream().use { input.copyTo(it) } }
        file.takeIf { it.length() > 0 }
    }.getOrNull()
}

/** Gives [target] the file the user picked, and says what happened; a file that is not usable audio is told apart. */
private suspend fun saveJingle(app: AppViewModel, uri: Uri, target: JingleTarget) {
    val file = copyToCache(app.zl, uri)
    val saved = file != null && runCatching { app.zl.core.call { it.setJingle(target, file.absolutePath) } }.isSuccess
    file?.delete()
    app.message = UiMessage(if (saved) R.string.msg_jingle_saved else R.string.msg_jingle_bad)
}

/** Opens the file picker for a jingle; the returned function takes the scope the file is for. */
@Composable
internal fun rememberJinglePicker(app: AppViewModel, game: GameEntry): (JingleScope) -> Unit {
    var scope by remember { mutableStateOf(JingleScope.GAME) }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        app.overlay = null
        if (uri != null) app.viewModelScope.launch { saveJingle(app, uri, targetOf(game, scope)) }
    }
    return { chosen ->
        scope = chosen
        picker.launch(arrayOf("audio/*"))
    }
}

/** Takes away the jingle of [game] for [scope] and says so. */
private fun removeJingle(app: AppViewModel, game: GameEntry, scope: JingleScope) {
    app.viewModelScope.launch {
        runCatching { app.zl.core.call { it.clearJingle(targetOf(game, scope)) } }
        app.message = UiMessage(R.string.msg_jingle_removed)
    }
}

/** The rows of the jingle submenu: pick for the game, pick for its console, and remove either. */
@Composable
internal fun jingleEntries(app: AppViewModel, game: GameEntry): List<MenuEntry> {
    val pick = rememberJinglePicker(app, game)
    return listOf(
        MenuEntry(Icons.Rounded.AudioFile, stringResource(R.string.menu_jingle_game)) { pick(JingleScope.GAME) },
        MenuEntry(Icons.Rounded.AudioFile, stringResource(R.string.menu_jingle_console, game.platformName)) {
            pick(JingleScope.CONSOLE)
        },
        MenuEntry(Icons.Rounded.MusicOff, stringResource(R.string.menu_jingle_remove_game)) {
            app.overlay = null
            removeJingle(app, game, JingleScope.GAME)
        },
        MenuEntry(Icons.Rounded.MusicOff, stringResource(R.string.menu_jingle_remove_console)) {
            app.overlay = null
            removeJingle(app, game, JingleScope.CONSOLE)
        },
    )
}
