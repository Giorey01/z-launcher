package dev.zlauncher.pods.builtin

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.zlauncher.core.CoreProvider
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.AchievementsProblem
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.RaAccount
import dev.zlauncher.core.nativecore.RaGameHit
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.pods.PodDialog
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/** Width of the dialogs. */
private val DIALOG_WIDTH = 560.dp

/** What changed in the account or the match: the open tabs read the achievements again when [version] moves. */
object AchievementsState {
    /** Bumped when the account or a match changed. */
    var version by mutableIntStateOf(0)
        private set

    /** Something the tabs show depends on changed. */
    fun changed() {
        version++
    }
}

/**
 * The RetroAchievements account (RF-54): the user's name and Web API key (the key is never shown back; left empty it keeps
 * the stored one). Saving stores both in the key store and checks them with the site. A dialog in the Pod's screen, drawn
 * with the launcher's own components; B (back) leaves the screen, which is only this dialog.
 */
@Composable
fun RaAccountScreen(host: PodHost) {
    val theme = LocalZTheme.current
    val scope = rememberCoroutineScope()
    val core = LocalContext.current.builtinServices().core
    val stored by produceAccount(core)
    var user by remember(stored) { mutableStateOf(stored?.user.orEmpty()) }
    var key by remember { mutableStateOf("") }
    var status by remember { mutableStateOf<Int?>(null) }
    var checking by remember { mutableStateOf(false) }
    val hasKey = stored?.hasKey == true
    val first = remember { FocusRequester() }
    LaunchedEffect(stored) { runCatching { first.requestFocus() } }
    val canSave = user.isNotBlank() && (hasKey || key.isNotBlank())
    val save: () -> Unit = {
        if (canSave && !checking) {
            checking = true
            scope.launch {
                status = saveAccount(core, user.trim(), key.trim().ifEmpty { null })
                checking = false
                if (status == null) host.close()
            }
        }
    }
    Box(Modifier.fillMaxSize()) {
        PodDialog(stringResource(R.string.ach_acc_title), host::close, maxWidth = DIALOG_WIDTH) {
            Text(stringResource(R.string.ach_acc_help), color = theme.textSecondary, fontSize = 14.sp)
            AccountFields(user, key, hasKey, first, save) { u, k -> user = u; key = k; status = null }
            status?.let { Text(stringResource(it), color = theme.accentStart, fontSize = 14.sp) }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
                if (hasKey) PadButton(stringResource(R.string.ach_acc_remove), { scope.launch { removeAccount(core); host.close() } })
                PadButton(stringResource(R.string.cancel), host::close)
                PadButton(stringResource(if (checking) R.string.ach_acc_checking else R.string.ach_acc_save), save)
            }
        }
    }
}

/** The stored account, read once off the main thread. */
@Composable
private fun produceAccount(core: CoreProvider) = androidx.compose.runtime.produceState<RaAccount?>(null) {
    value = runCatching { core.call { it.raAccount() } }.getOrNull()
}

/** The user name field (it takes the focus first) and the key field; [onEdit] gets both values after a change. */
@Composable
private fun AccountFields(
    user: String,
    key: String,
    hasKey: Boolean,
    first: FocusRequester,
    onDone: () -> Unit,
    onEdit: (String, String) -> Unit,
) {
    OutlinedTextField(
        user,
        { onEdit(it, key) },
        Modifier.fillMaxWidth().focusRequester(first),
        singleLine = true,
        label = { Text(stringResource(R.string.ach_acc_user_label)) },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Text, imeAction = ImeAction.Next),
    )
    OutlinedTextField(
        key,
        { onEdit(user, it) },
        Modifier.fillMaxWidth(),
        singleLine = true,
        label = { Text(stringResource(if (hasKey) R.string.ach_acc_key_label_set else R.string.ach_acc_key_label)) },
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
    )
}

/** Stores the account and checks it; the text to show under the fields, or `null` when it works. */
private suspend fun saveAccount(core: CoreProvider, user: String, key: String?): Int? = try {
    core.call { it.setRaAccount(user, key) }
    AchievementsState.changed()
    when (core.call { it.checkRaAccount() }) {
        null -> null
        AchievementsProblem.KEY_REFUSED, AchievementsProblem.NO_ACCOUNT -> R.string.ach_acc_refused
        else -> R.string.ach_acc_unreachable
    }
} catch (_: CoreException.InvalidInput) {
    R.string.ach_acc_malformed
} catch (_: CoreException) {
    R.string.ach_acc_unreachable
}

/** Forgets the stored account. */
private suspend fun removeAccount(core: CoreProvider) {
    runCatching { core.call { it.setRaAccount("", "") } }
    AchievementsState.changed()
}

/**
 * Matching a game with RetroAchievements by hand (RF-54), for a game whose hash the site does not know: a search over the
 * list of games of its console, and A on a result matches it. "Forget the match" drops a match and lets the hash decide again.
 * The route carries the game's id and title.
 */
@Composable
fun MatchScreen(host: PodHost, route: PodRoute) {
    val theme = LocalZTheme.current
    val scope = rememberCoroutineScope()
    val core = LocalContext.current.builtinServices().core
    val gameId = route.args["gameId"]?.toLongOrNull() ?: return
    var query by remember { mutableStateOf(route.args["title"].orEmpty()) }
    var hits by remember { mutableStateOf<List<RaGameHit>?>(null) }
    var failed by remember { mutableStateOf(false) }
    var searching by remember { mutableStateOf(false) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val search: () -> Unit = {
        if (query.isNotBlank() && !searching) {
            searching = true
            scope.launch {
                val found = runCatching { core.call { it.raSearch(gameId, query.trim()) } }
                hits = found.getOrNull()
                failed = found.isFailure
                searching = false
            }
        }
    }
    PodDialog(stringResource(R.string.ach_match_title), host::close, maxWidth = DIALOG_WIDTH) {
        Text(stringResource(R.string.ach_match_help), color = theme.textSecondary, fontSize = 14.sp)
        OutlinedTextField(
            query,
            { query = it },
            Modifier.fillMaxWidth().focusRequester(first),
            singleLine = true,
            label = { Text(stringResource(R.string.ach_match_label)) },
            keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
            keyboardActions = KeyboardActions(onSearch = { search() }),
        )
        if (failed) Text(stringResource(R.string.ach_match_failed), color = theme.accentStart, fontSize = 14.sp)
        Hits(core, hits, gameId, host)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            PadButton(stringResource(R.string.ach_match_forget), { scope.launch { forget(core, gameId); host.close() } })
            PadButton(stringResource(R.string.cancel), host::close)
            PadButton(stringResource(if (searching) R.string.ach_match_searching else R.string.ach_match_search), search)
        }
    }
}

/** The games the search found; A on one matches the game with it. */
@Composable
private fun Hits(core: CoreProvider, hits: List<RaGameHit>?, gameId: Long, host: PodHost) {
    val theme = LocalZTheme.current
    val scope = rememberCoroutineScope()
    if (hits != null && hits.isEmpty()) {
        Text(stringResource(R.string.ach_match_none), color = theme.textSecondary, fontSize = 14.sp)
    }
    Column(Modifier.heightIn(max = 260.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (hit in hits.orEmpty().take(MAX_SHOWN_HITS)) {
            PadTile({ scope.launch { match(core, gameId, hit.id, host) } }, Modifier.fillMaxWidth()) {
                Row(Modifier.padding(10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(hit.title, Modifier.weight(1f), color = theme.textPrimary, fontSize = 15.sp, maxLines = 1)
                    Text(stringResource(R.string.ach_match_count, hit.achievements.toInt()), color = theme.textSecondary, fontSize = 12.sp)
                }
            }
        }
    }
}

/** Results listed at most (the core returns more; a long list is not reachable with the pad anyway). */
private const val MAX_SHOWN_HITS = 6

/** Matches the game with the RetroAchievements game [raGameId], tells the user and leaves the screen. */
private suspend fun match(core: CoreProvider, gameId: Long, raGameId: Long, host: PodHost) {
    val saved = runCatching { core.call { it.raMatch(gameId, raGameId) } }.isSuccess
    AchievementsState.changed()
    if (saved) host.close()
}

/** Drops the match of a game so the hash decides again. */
private suspend fun forget(core: CoreProvider, gameId: Long) {
    runCatching { core.call { it.raMatch(gameId, null) } }
    AchievementsState.changed()
}
