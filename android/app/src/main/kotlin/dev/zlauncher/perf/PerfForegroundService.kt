package dev.zlauncher.perf

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import dev.zlauncher.R

/** Id of the one notification of the performance sampling. */
private const val NOTIFICATION_ID = 7302

/** Channel of the performance sampling. */
private const val CHANNEL_ID = "perf_sampling"

/** Name of the extra that says whether a recording (and not a live view) is running. */
private const val EXTRA_RECORDING = "recording"

/**
 * Keeps the process in the foreground while a recording or a live view of the performance runs, with one notification
 * (`docs/spec/overlay.md` section 1: a service only for a function the user asked for, and only for its length). The sampling
 * itself is not here: it lives in [PerfController]; this service only holds the process up.
 */
class PerfForegroundService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notification = notification(this, intent?.getBooleanExtra(EXTRA_RECORDING, false) ?: false)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        return START_NOT_STICKY
    }

    /** Building the notification. */
    companion object {
        /** The intent that starts the service for a recording or a live view. */
        fun intent(context: Context, recording: Boolean): Intent =
            Intent(context, PerfForegroundService::class.java).putExtra(EXTRA_RECORDING, recording)

        /** The notification for a recording or a live view. */
        private fun notification(context: Context, recording: Boolean): Notification {
            ensureChannel(context)
            val title = if (recording) R.string.perf_notification_recording else R.string.perf_notification_live
            return NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(android.R.drawable.stat_notify_sync)
                .setContentTitle(context.getString(title))
                .setContentText(context.getString(R.string.perf_notification_text))
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setSilent(true)
                .build()
        }

        /** The channel (low importance: no sound). */
        private fun ensureChannel(context: Context) {
            val manager = context.getSystemService(NotificationManager::class.java) ?: return
            if (manager.getNotificationChannel(CHANNEL_ID) != null) return
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL_ID, context.getString(R.string.perf_channel), NotificationManager.IMPORTANCE_LOW),
            )
        }
    }
}

/**
 * [PerfForeground] on [PerfForegroundService]. Starting a foreground service from the background can be refused by Android
 * 12 and later; the sampling then goes on without it, though Android is freer to stop the process; a refusal is not an error.
 */
class ServicePerfForeground(private val context: Context) : PerfForeground {
    override fun start(recording: Boolean) {
        runCatching { ContextCompat.startForegroundService(context, PerfForegroundService.intent(context, recording)) }
    }

    override fun stop() {
        runCatching { context.stopService(Intent(context, PerfForegroundService::class.java)) }
    }
}
