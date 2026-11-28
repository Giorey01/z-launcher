package dev.zlauncher.pods.builtin.saves

import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.ScopeOutcome
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.nav.UiMessage

/**
 * The snapshot at the end of a game (RF-58, docs/spec/saves.md section 6.1). The launcher calls it when it counts the
 * end of a session, whether or not a screen of the Saves Pod is open (a Pod only gets `GameEnded` while it has a screen).
 * The core copies every reachable scope of the game; the notice appears only when something was copied or an emulator
 * could not be reached.
 */
object SavesAfterGame {
    /** Takes the snapshots for [gameId] and tells the user what matters. */
    suspend fun run(app: AppViewModel, gameId: Long) {
        try {
            val packages = app.zl.apps.list().map { it.packageName }
            val outcomes = app.zl.core.call { it.snapshotAfterGame(gameId, packages) }
            val names = outcomes.filter { it.status == "UNREACHABLE" }.mapNotNull { emulatorName(app, packages, it) }.distinct()
            noticeOf(outcomes, names)?.let { app.message = it }
        } catch (_: CoreException) {
            // A vault failure must never get in the way of the end of a game: the user sees it in the Saves tab.
        }
    }

    /** The notice for [outcomes]: copies made first, else the first emulator out of reach; `null` when there is nothing to say. */
    internal fun noticeOf(outcomes: List<ScopeOutcome>, unreachableNames: List<String>): UiMessage? {
        val created = outcomes.count { it.status == "CREATED" }
        return when {
            created > 0 -> UiMessage(R.string.saves_auto_toast, listOf(created.toString()))
            unreachableNames.isNotEmpty() -> UiMessage(R.string.saves_auto_unreachable, listOf(unreachableNames.first()))
            else -> null
        }
    }

    /** The display name of the emulator of an unreachable [outcome]. */
    private suspend fun emulatorName(app: AppViewModel, packages: List<String>, outcome: ScopeOutcome): String? =
        app.zl.core.call { it.saveEmulators(packages) }.firstOrNull { it.id == outcome.scope.emulator }?.name
}
