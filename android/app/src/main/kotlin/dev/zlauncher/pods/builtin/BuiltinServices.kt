package dev.zlauncher.pods.builtin

import android.content.Context
import dev.zlauncher.core.CoreProvider

/**
 * What the Pods built into the launcher may reach besides the Pod contract: the core, the installed packages and the
 * Shizuku permission. The application implements it and a built-in Pod gets it with [builtinServices]; a Pod from outside
 * has no such door and goes through `PodHost`.
 */
interface BuiltinServices {
    /** The Rust core. */
    val core: CoreProvider

    /** Package names of the launcher activities installed on the device. */
    suspend fun installedPackages(): List<String>

    /** Asks the user for the Shizuku permission; [then] runs when the answer is in. */
    fun requestShizukuPermission(then: () -> Unit)
}

/** The services of the launcher for a built-in Pod, from any [Context] of the application. */
fun Context.builtinServices(): BuiltinServices = applicationContext as BuiltinServices
