package dev.zlauncher.overlay

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings

/** "Display over other apps": what the bubble over the game needs (`docs/spec/overlay.md` §2). */
object OverlayPermission {
    /** Whether the user gave it. */
    fun granted(context: Context): Boolean = Settings.canDrawOverlays(context)

    /** The system page where the user gives it to this app. */
    fun settingsIntent(context: Context): Intent =
        Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}"))
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
}
