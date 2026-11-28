package dev.zlauncher.pods.builtin.saves

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.SaveEmulator
import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.pods.PodHost
import dev.zlauncher.ui.pad.PadButton
import dev.zlauncher.ui.theme.LocalZTheme

/** What the vault shows at a position of its list: a heading, a warning or a scope. */
private sealed interface VaultItem {
    /** The name of a console. */
    data class Console(val platform: String) : VaultItem

    /** An emulator whose saves cannot be reached. */
    data class Warning(val emulator: SaveEmulator) : VaultItem

    /** A scope with versions or shared files. */
    data class Scope(val scope: SaveScope) : VaultItem
}

/** Emulators whose saves cannot be reached for lack of a permission, Shizuku or a folder. */
private fun blocked(emulators: List<SaveEmulator>): List<SaveEmulator> = emulators.filter { it.reach in UNREACHABLE_CODES }

/** Makes B close the open dialog of [state] before the screen is left. */
@Composable
private fun CloseDialogOnBack(state: SavesState) {
    DisposableEffect(state) {
        SavesBack.handler = {
            val open = state.dialog != null
            if (open) state.dialog = null
            open
        }
        onDispose { SavesBack.handler = null }
    }
}

/** The Saves tab of a game's sheet (RF-33): the scopes of the game, the warnings and the actions. */
@Composable
fun SavesTab(host: PodHost, game: GameEntry) {
    val theme = LocalZTheme.current
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val state = remember(game.id) { SavesState(context, scope, game.id) { host.toast(it) } }
    LaunchedEffect(game.id) { state.load() }
    CloseDialogOnBack(state)
    val data = state.game
    Box(Modifier.fillMaxSize()) {
        if (data == null) return@Box
        val warnings = blocked(data.emulators)
        if (data.scopes.isEmpty() && warnings.isEmpty()) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text(stringResource(R.string.saves_none_for_game), color = theme.textSecondary, fontSize = 16.sp)
            }
        }
        LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            items(warnings, key = { "w:" + it.id }) { EmulatorWarning(state, it) }
            items(data.scopes, key = { it.scope.emulator + "/" + it.scope.location }) { ScopeRow(state, it, withGame = false) }
        }
        SavesDialogs(state)
    }
}

/** The Vault (RF-60): every console with snapshots or shared saves, the emulators out of reach, and the settings. */
@Composable
fun SavesVault(host: PodHost) {
    val theme = host.theme
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val state = remember { SavesState(context, scope, null) { host.toast(it) } }
    LaunchedEffect(Unit) { state.load() }
    CloseDialogOnBack(state)
    Box(Modifier.fillMaxSize().background(theme.backgroundBrush()).padding(horizontal = 24.dp, vertical = 20.dp)) {
        Column(Modifier.fillMaxSize()) {
            VaultHeader(host, state)
            Spacer(Modifier.height(16.dp))
            VaultList(state)
        }
        SavesDialogs(state)
    }
}

/** The title row of the Vault with its buttons. */
@Composable
private fun VaultHeader(host: PodHost, state: SavesState) {
    val theme = LocalZTheme.current
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.Rounded.Save, null, tint = theme.accentStart, modifier = Modifier.size(32.dp))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f)) {
            Text(stringResource(R.string.saves_title), color = theme.textPrimary, fontSize = 22.sp, fontWeight = FontWeight.Bold)
            Text(stringResource(R.string.saves_vault_sub), color = theme.textSecondary, fontSize = 13.sp)
        }
        val auto = stringResource(if (state.auto) R.string.saves_auto_on else R.string.saves_auto_off)
        PadButton(auto, { state.toggleAuto() })
        Spacer(Modifier.width(10.dp))
        VaultImport(state)
        Spacer(Modifier.width(10.dp))
        PadButton(stringResource(R.string.saves_close), { host.close() })
    }
}

/** The button that imports a ZIP into the scope its manifest names. */
@Composable
private fun VaultImport(state: SavesState) {
    val context = LocalContext.current
    val pick = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let { context.contentResolver.openInputStream(it) }?.let { state.importZip(it, null) }
    }
    PadButton(stringResource(R.string.saves_import_vault), { pick.launch(arrayOf("application/zip", "application/octet-stream")) })
}

/** The list of the Vault: warnings first, then each console with its scopes. */
@Composable
private fun VaultList(state: SavesState) {
    val theme = LocalZTheme.current
    val vault = state.vault ?: return
    val rows = buildList {
        blocked(vault.emulators).forEach { add(VaultItem.Warning(it)) }
        vault.consoles.forEach { console ->
            add(VaultItem.Console(console.platform))
            console.scopes.forEach { add(VaultItem.Scope(it)) }
        }
    }
    if (rows.isEmpty()) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(stringResource(R.string.saves_vault_empty), color = theme.textSecondary, fontSize = 16.sp)
        }
        return
    }
    LazyColumn(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        items(rows, key = ::keyOf) { item ->
            when (item) {
                is VaultItem.Console -> Text(item.platform.uppercase(), color = theme.accentStart, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                is VaultItem.Warning -> EmulatorWarning(state, item.emulator)
                is VaultItem.Scope -> ScopeRow(state, item.scope, withGame = true)
            }
        }
    }
}

/** A stable key of a row of the Vault. */
private fun keyOf(item: VaultItem): String = when (item) {
    is VaultItem.Console -> "c:" + item.platform
    is VaultItem.Warning -> "w:" + item.emulator.id
    is VaultItem.Scope -> "s:" + item.scope.scope.emulator + "/" + item.scope.scope.location + "/" + item.scope.scope.gameId
}
