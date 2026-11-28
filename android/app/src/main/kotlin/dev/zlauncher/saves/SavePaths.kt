package dev.zlauncher.saves

import dev.zlauncher.core.nativecore.SaveAccessState
import dev.zlauncher.core.nativecore.ShizukuState

/** Where a path can be reached from (docs/spec/saves.md section 4). */
object SavePaths {
    /** Whether [path] has two consecutive segments `Android` and `data` or `obb` (in any case): Android keeps it from apps. */
    fun isRestricted(path: String): Boolean {
        val segments = path.split('/').filter { it.isNotEmpty() }
        return segments.zipWithNext().any { (a, b) ->
            a.equals("android", ignoreCase = true) && (b.equals("data", ignoreCase = true) || b.equals("obb", ignoreCase = true))
        }
    }

    /** Whether [path] must go through the Shizuku service: restricted, and not open to the app itself. */
    fun needsShizuku(path: String, state: SaveAccessState): Boolean = isRestricted(path) && !(state.allFiles && state.androidDataDirect)

    /** The state of Shizuku from the three facts the system gives. */
    fun shizukuState(installed: Boolean, running: Boolean, granted: Boolean): ShizukuState = when {
        running && granted -> ShizukuState.READY
        running -> ShizukuState.NO_PERMISSION
        installed -> ShizukuState.NOT_RUNNING
        else -> ShizukuState.NOT_INSTALLED
    }
}
