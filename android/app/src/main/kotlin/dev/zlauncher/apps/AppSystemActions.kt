package dev.zlauncher.apps

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.Settings

/**
 * What Android lets a launcher do to another app: open its system page (where the user clears cache and data,
 * which a third-party app cannot do by itself) and ask the system to uninstall it.
 */
object AppSystemActions {
    /** The `package:` URI of [packageName]. */
    private fun uriOf(packageName: String): Uri = Uri.fromParts("package", packageName, null)

    /** Whether [packageName] can be uninstalled: installed and not part of the system image. */
    fun canUninstall(context: Context, packageName: String): Boolean = try {
        val info = context.packageManager.getApplicationInfo(packageName, 0)
        info.flags and ApplicationInfo.FLAG_SYSTEM == 0
    } catch (_: PackageManager.NameNotFoundException) {
        false
    }

    /** Opens the system page of [packageName] on the display of [context]; false when no page answered. */
    fun openDetails(context: Context, packageName: String): Boolean =
        start(context, Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, uriOf(packageName)))

    /** Asks the system to uninstall [packageName]; the system shows its own confirmation. */
    fun uninstall(context: Context, packageName: String): Boolean =
        start(context, Intent(Intent.ACTION_DELETE, uriOf(packageName)))

    /** Starts [intent] from [context], so it opens on the same display. */
    private fun start(context: Context, intent: Intent): Boolean = try {
        context.startActivity(intent)
        true
    } catch (_: ActivityNotFoundException) {
        false
    }
}
