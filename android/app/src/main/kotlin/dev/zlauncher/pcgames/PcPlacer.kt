package dev.zlauncher.pcgames

import android.os.RemoteException
import dev.zlauncher.core.nativecore.PcPlacement
import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.saves.shizuku.IFileService
import dev.zlauncher.saves.shizuku.ShizukuClient

/** A step of a placement failed; [code] is the service's `NOT_FOUND`, `DENIED`, `IO` or `INVALID`. */
class PlacementFailure(val code: String) : Exception(code)

/**
 * The privileged file work of one placement (`docs/spec/pc-games.md` §3.6), bound to the two paths of [begin]. The real
 * one talks to the Shizuku file service; tests give a fake. Every call may throw [PlacementFailure].
 */
interface PlacementFiles {
    /** Binds the placement to the folder [source] and the not yet existing [target]. */
    fun begin(source: String, target: String)

    /** Renames the source to the target; `false` when the system refuses (another volume), nothing changed. */
    fun rename(): Boolean

    /** Copies the source to the target and compares every file. */
    fun copy()

    /** Deletes the source; only after [copy] succeeded. */
    fun deleteSource()

    /** Deletes what a failed [copy] left at the target. */
    fun deleteTarget()

    /** Forgets the placement. */
    fun end()
}

/** What a placement asks the system for, so a test can give its own. */
interface PlacementEnvironment {
    /** The state of Shizuku. */
    fun shizuku(): ShizukuState

    /** The privileged file work, `null` when the service cannot be reached (it may take a few seconds to start). */
    fun files(): PlacementFiles?
}

/** The real system: the Shizuku file service of [ShizukuClient]. */
class ShizukuPlacementEnvironment(private val client: ShizukuClient) : PlacementEnvironment {
    override fun shizuku(): ShizukuState = client.state()

    override fun files(): PlacementFiles? = client.files()?.let(::ShizukuPlacementFiles)
}

/** [PlacementFiles] over the Shizuku file service: a failure of the service becomes a [PlacementFailure] with its code. */
class ShizukuPlacementFiles(private val service: IFileService) : PlacementFiles {
    override fun begin(source: String, target: String) = remote { service.placeBegin(source, target) }

    override fun rename(): Boolean = remote { service.placeRename() }

    override fun copy() = remote { service.placeCopy() }

    override fun deleteSource() = remote { service.placeDeleteSource() }

    override fun deleteTarget() = remote { service.placeDeleteTarget() }

    override fun end() = remote { service.placeEnd() }

    /** Runs [call], turning what Binder throws into a [PlacementFailure]. */
    @Suppress("SwallowedException")
    private inline fun <T> remote(call: () -> T): T = try {
        call()
    } catch (e: IllegalStateException) {
        throw PlacementFailure(e.message.orEmpty())
    } catch (e: RemoteException) {
        throw PlacementFailure("IO")
    }
}

/** Refusal codes of the placement: the three states of Shizuku (docs/spec/saves.md section 5, spelled as the PC codes are). */
object PlacementCodes {
    /** Shizuku is not installed. */
    const val SHIZUKU_NOT_INSTALLED = "shizuku_not_installed"

    /** Shizuku is installed but not running. */
    const val SHIZUKU_NOT_RUNNING = "shizuku_not_running"

    /** Shizuku is running and has not given the launcher its permission. */
    const val SHIZUKU_NO_PERMISSION = "shizuku_no_permission"

    /** The service did not start, or the folder cannot be written (the core's own code). */
    const val STORAGE_UNREACHABLE = "storage_unreachable"

    /** The folder could not be moved or copied (the core's own code). */
    const val MOVE_FAILED = "move_failed"

    /** All the codes the app adds to the core's. */
    val ALL: List<String> = listOf(SHIZUKU_NOT_INSTALLED, SHIZUKU_NOT_RUNNING, SHIZUKU_NO_PERMISSION)
}

/**
 * Carries out a [PcPlacement] with the privileged file service: rename on the same volume, else a verified copy and, for a
 * move, the deletion of the original (never before the copy was verified). The core decided everything; this only does
 * the file work and maps what goes wrong to a refusal code.
 */
object PcPlacer {
    /** The refusal for a Shizuku that is not ready, `null` when it is. */
    fun shizukuCode(state: ShizukuState): String? = when (state) {
        ShizukuState.READY -> null
        ShizukuState.NO_PERMISSION -> PlacementCodes.SHIZUKU_NO_PERMISSION
        ShizukuState.NOT_RUNNING -> PlacementCodes.SHIZUKU_NOT_RUNNING
        ShizukuState.NOT_INSTALLED -> PlacementCodes.SHIZUKU_NOT_INSTALLED
    }

    /** Places the folder of [plan]; `null` when it is at its target, else the refusal code. Blocks: call it off the main thread. */
    fun place(plan: PcPlacement, env: PlacementEnvironment): String? {
        val notReady = shizukuCode(env.shizuku())
        val files = if (notReady == null) env.files() else null
        return when {
            notReady != null -> notReady
            files == null -> PlacementCodes.STORAGE_UNREACHABLE
            else -> try {
                carryOut(plan, files)
            } finally {
                runCatching { files.end() }
            }
        }
    }

    /** The steps: bind, rename (a move only), copy, delete the source (a move only). */
    private fun carryOut(plan: PcPlacement, files: PlacementFiles): String? {
        val bound = attempt { files.begin(plan.source, plan.target) }
        if (bound != null || (!plan.copyInstead && renamed(files))) return bound
        val copied = attempt({ runCatching { files.deleteTarget() } }) { files.copy() }
        return copied ?: if (plan.copyInstead) null else attempt { files.deleteSource() }
    }

    /** Runs [step]; `null` when it worked, else the refusal code of its failure, after [cleanup]. */
    private inline fun attempt(cleanup: () -> Unit = {}, step: () -> Unit): String? = try {
        step()
        null
    } catch (e: PlacementFailure) {
        cleanup()
        codeOf(e)
    }

    /** Whether the system renamed the folder; a refusal or a failure of the rename falls back to the copy. */
    @Suppress("SwallowedException")
    private fun renamed(files: PlacementFiles): Boolean = try {
        files.rename()
    } catch (e: PlacementFailure) {
        false
    }

    /** The refusal of a failed step: a folder Android keeps from us is the storage's fault, anything else the move's. */
    private fun codeOf(e: PlacementFailure): String =
        if (e.code == "DENIED") PlacementCodes.STORAGE_UNREACHABLE else PlacementCodes.MOVE_FAILED
}
