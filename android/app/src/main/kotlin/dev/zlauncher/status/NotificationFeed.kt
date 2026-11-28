package dev.zlauncher.status

import android.app.Notification
import android.app.PendingIntent
import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager
import android.service.notification.NotificationListenerService
import android.service.notification.StatusBarNotification
import androidx.core.app.NotificationManagerCompat
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.lang.ref.WeakReference

/**
 * The notifications the status panel lists, fed by [StatusNotificationService] once the user has granted the
 * notification access in the system settings (RF-68). Without that access the list stays empty.
 */
object NotificationFeed {
    /** The listener service while it is connected. */
    private var service: WeakReference<StatusNotificationService>? = null

    /** What the system reported, to open and dismiss by key. */
    private var live: List<StatusBarNotification> = emptyList()

    /** The rows to show, newest first. */
    private val rowsState = MutableStateFlow<List<NotificationRow>>(emptyList())

    /** The rows to show, newest first. */
    val rows: StateFlow<List<NotificationRow>> = rowsState.asStateFlow()

    /** Whether the user has granted the notification access to this app. */
    fun granted(context: Context): Boolean =
        NotificationManagerCompat.getEnabledListenerPackages(context).contains(context.packageName)

    /** The service connected: the feed starts to follow it. */
    internal fun attach(listener: StatusNotificationService) {
        service = WeakReference(listener)
        refresh(listener)
    }

    /** The service went away: nothing is listed any more. */
    internal fun detach() {
        service = null
        live = emptyList()
        rowsState.value = emptyList()
    }

    /** Reads the active notifications again from [listener]. */
    internal fun refresh(listener: NotificationListenerService) {
        live = try {
            listener.activeNotifications?.toList().orEmpty()
        } catch (_: SecurityException) {
            emptyList()
        }
        rowsState.value = visibleRows(live.map { rowOf(listener, it) })
    }

    /** Asks the system to rebind the listener when the access was granted but the service is not connected. */
    fun rebind(context: Context) {
        if (service?.get() == null && granted(context)) {
            NotificationListenerService.requestRebind(ComponentName(context, StatusNotificationService::class.java))
        }
    }

    /** Runs the action of the notification with [key]; `false` when there is none (or it is gone). */
    fun open(key: String): Boolean {
        val intent: PendingIntent = live.firstOrNull { it.key == key }?.notification?.contentIntent ?: return false
        return try {
            intent.send()
            true
        } catch (_: PendingIntent.CanceledException) {
            false
        }
    }

    /** Dismisses the notification with [key]. */
    fun dismiss(key: String) {
        service?.get()?.cancelNotification(key)
    }

    /** One system notification as a panel row. */
    private fun rowOf(context: Context, sbn: StatusBarNotification): NotificationRow {
        val extras = sbn.notification.extras
        val app = try {
            val info = context.packageManager.getApplicationInfo(sbn.packageName, 0)
            context.packageManager.getApplicationLabel(info).toString()
        } catch (_: PackageManager.NameNotFoundException) {
            sbn.packageName
        }
        return NotificationRow(
            key = sbn.key,
            app = app,
            title = extras.getCharSequence(Notification.EXTRA_TITLE)?.toString().orEmpty(),
            text = extras.getCharSequence(Notification.EXTRA_TEXT)?.toString().orEmpty(),
            dismissible = sbn.isClearable,
            openable = sbn.notification.contentIntent != null,
            groupSummary = sbn.notification.flags and Notification.FLAG_GROUP_SUMMARY != 0,
            postedAt = sbn.postTime,
            packageName = sbn.packageName,
        )
    }
}

/** The system service that reports the notifications to [NotificationFeed]; it only runs with the user's access. */
class StatusNotificationService : NotificationListenerService() {
    /** The access is on and the service is connected. */
    override fun onListenerConnected() = NotificationFeed.attach(this)

    /** The service is disconnected. */
    override fun onListenerDisconnected() = NotificationFeed.detach()

    /** A notification appeared. */
    override fun onNotificationPosted(sbn: StatusBarNotification?) = NotificationFeed.refresh(this)

    /** A notification went away. */
    override fun onNotificationRemoved(sbn: StatusBarNotification?) = NotificationFeed.refresh(this)
}
