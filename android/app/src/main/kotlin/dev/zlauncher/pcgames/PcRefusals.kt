package dev.zlauncher.pcgames

import dev.zlauncher.R
import dev.zlauncher.core.nativecore.PcClient
import dev.zlauncher.nav.UiMessage

/** The codes the add refuses with (the core's and the three of the placement) and the string that says each; the order is the one of the spec (`docs/spec/pc-games.md` §6). */
private val REFUSALS: Map<String, Int> = linkedMapOf(
    "no_executable" to R.string.msg_pc_no_executable,
    "ambiguous_executable" to R.string.msg_pc_ambiguous_executable,
    "not_pe" to R.string.msg_pc_not_pe,
    "client_missing" to R.string.msg_pc_client_missing,
    "client_unsupported" to R.string.msg_pc_client_unsupported,
    "storage_not_set" to R.string.msg_pc_storage_not_set,
    "storage_unreachable" to R.string.msg_pc_storage_unreachable,
    "move_failed" to R.string.msg_pc_move_failed,
    "already_added" to R.string.msg_pc_already_added,
    "no_container" to R.string.msg_pc_no_container,
    "outside_drives" to R.string.msg_pc_outside_drives,
    "needs_client_id" to R.string.msg_pc_needs_client_id,
    "bad_client_id" to R.string.msg_pc_bad_client_id,
    PlacementCodes.SHIZUKU_NOT_INSTALLED to R.string.msg_pc_shizuku_not_installed,
    PlacementCodes.SHIZUKU_NOT_RUNNING to R.string.msg_pc_shizuku_not_running,
    PlacementCodes.SHIZUKU_NO_PERMISSION to R.string.msg_pc_shizuku_no_permission,
)

/** Every refusal code the app has a text for. */
val PC_REFUSAL_CODES: List<String> = REFUSALS.keys.toList()

/** The translated message of a refusal [code]; a code the app does not know yet says the code itself. */
fun pcRefusalMessage(code: String): UiMessage =
    REFUSALS[code]?.let { UiMessage(it) } ?: UiMessage(R.string.msg_pc_unknown, listOf(code))

/** What the dialog of a refusal offers beside closing it. */
fun pcRefusalAction(code: String): PcRefusalAction = when (code) {
    "storage_not_set", "client_missing", "storage_unreachable", "no_container", "outside_drives" -> PcRefusalAction.OPEN_SETTINGS
    "already_added" -> PcRefusalAction.OPEN_GAME
    "ambiguous_executable" -> PcRefusalAction.CHOOSE_EXE
    PlacementCodes.SHIZUKU_NO_PERMISSION -> PcRefusalAction.REQUEST_SHIZUKU
    PlacementCodes.SHIZUKU_NOT_INSTALLED, PlacementCodes.SHIZUKU_NOT_RUNNING -> PcRefusalAction.OPEN_SHIZUKU
    else -> PcRefusalAction.NONE
}

/**
 * The client a new game goes to when the user did not choose one: the default of the settings when it is installed,
 * else the only installed one; `null` when there is no way to tell (none installed, or several and no default).
 */
fun pickPcClient(clients: List<PcClient>, default: String?): String? =
    clients.firstOrNull { it.id == default }?.id ?: clients.singleOrNull()?.id
