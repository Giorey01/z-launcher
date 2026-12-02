package dev.zlauncher.pcgames

import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.PcAddResult
import dev.zlauncher.core.nativecore.PcExecutable
import dev.zlauncher.core.nativecore.PcGameRequest
import dev.zlauncher.core.nativecore.ScanListener
import dev.zlauncher.pods.PcGameAddRequest
import dev.zlauncher.pods.PcGameAddResult
import dev.zlauncher.pods.PcGameCandidate
import dev.zlauncher.pods.PcGameCodes
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * The one call that adds a PC game (`docs/spec/pc-games.md` §1): the core's pipeline, off the main thread. The "Add game"
 * flow ([PcAddFlow]) and the Pods ([dev.zlauncher.pods.PodHost.addPcGame]) both go through it, so the two entrances cannot
 * drift apart. A refusal is the returned [PcAddResult.Refused]; `CoreException` is for what broke.
 *
 * When the client's storage folder is inside `Android/data` the core answers [PcAddResult.NeedsPlacement] (it cannot write
 * there): the folder is placed with the privileged file service of [env] ([PcPlacer], §3.6) and the core finishes the add.
 * The caller never sees `NeedsPlacement`: it gets the game, or a refusal (the core's, or `shizuku_not_installed`,
 * `shizuku_not_running`, `shizuku_no_permission`, `storage_unreachable`, `move_failed` from the placement).
 */
suspend fun CoreProvider.addPcGame(request: PcGameRequest, listener: ScanListener, env: PlacementEnvironment): PcAddResult {
    val first = call { it.addPcGame(request, listener) }
    val placement = (first as? PcAddResult.NeedsPlacement)?.placement ?: return first
    val failure = withContext(Dispatchers.IO) { PcPlacer.place(placement, env) }
    return if (failure != null) PcAddResult.Refused(failure, emptyList(), null, null) else call { it.finishPcPlacement(placement, listener) }
}

/**
 * The core's request for a Pod's [PcGameAddRequest]: the same four fields (the container is the client's default of the
 * settings), a blank title counts as none; [clientId] is the id of the client for a client whose ids the user reads in it.
 */
fun PcGameAddRequest.toCore(clientId: String? = null): PcGameRequest =
    PcGameRequest(folder, exe, title?.takeIf { it.isNotBlank() }, client, null, clientId)

/** The Pod-facing candidate for an executable the core found; the FFI type does not leave the app. */
private fun PcExecutable.toPod(): PcGameCandidate = PcGameCandidate(path, relative, bits.toInt(), machine)

/** The Pod-facing answer for the core's [PcAddResult]: the same codes, plain types (a placement is always finished before this, [addPcGame]). */
fun PcAddResult.toPod(): PcGameAddResult = when (this) {
    is PcAddResult.Added -> PcGameAddResult.Added(gameId)
    is PcAddResult.Refused -> PcGameAddResult.Refused(code, candidates.map { it.toPod() }, gameId, exe)
    is PcAddResult.NeedsPlacement -> PcGameAddResult.Refused(PcGameCodes.CORE_ERROR)
}
