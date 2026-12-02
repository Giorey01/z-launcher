package dev.zlauncher.overlay

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings

/**
 * "Display over other apps": what the bubble over the game needs (`docs/spec/overlay.md` §2); and the accessibility
 * service of the pad shortcut (RF-88), which the user turns on in the system settings.
 */
object OverlayPermission {
    /** Whether the user gave it. */
    fun granted(context: Context): Boolean = Settings.canDrawOverlays(context)

    /** The system page where the user gives it to this app. */
    fun settingsIntent(context: Context): Intent =
        Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    /** Whether the pad shortcut's accessibility service is turned on. */
    fun keyServiceOn(context: Context): Boolean {
        val on = Settings.Secure.getString(context.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES).orEmpty()
        val name = context.packageName + "/" + dev.zlauncher.overlay.trigger.OverlayKeyService::class.java.name
        return isListed(on, name, context.packageName)
    }

    /** Whether the system's list [enabled] (names joined by ':') holds the service [name], in full or short form. */
    internal fun isListed(enabled: String, name: String, packageName: String): Boolean {
        val short = name.replace(packageName + "/" + packageName, packageName + "/")
        return enabled.split(':').any { it.equals(name, ignoreCase = true) || it.equals(short, ignoreCase = true) }
    }

    /** The system page of the accessibility services. */
    fun accessibilityIntent(): Intent = Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
}
