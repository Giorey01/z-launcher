package dev.zlauncher.audio

import android.app.Activity
import android.app.Application
import android.media.AudioManager
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.Window
import dev.zlauncher.BuildConfig

/** Log tag of the latency line; `adb logcat -s ZLatency`. */
private const val TAG = "ZLatency"

/** Buffers the audio mixer holds between the app and the speaker, for the estimate (double buffering). */
internal const val MIXER_BUFFERS = 2

/** Milliseconds in a second. */
private const val MS_PER_SECOND = 1000.0

/** Sample rate assumed when the system does not say. */
private const val DEFAULT_RATE_HZ = 48_000

/** Frames per buffer assumed when the system does not say. */
private const val DEFAULT_FRAMES = 256

/** The time the mixer's buffering adds, in milliseconds, for a buffer of [frames] frames at [rateHz]. */
internal fun bufferMs(frames: Int, rateHz: Int): Double = MIXER_BUFFERS * frames * MS_PER_SECOND / rateHz

/**
 * Debug-only measurement of the navigation sound latency (RF-51): for each button press that makes a sound it writes
 * one log line with the time the input pipeline took (kernel event to the app), the time the app took (to the call
 * that hands the sound to the audio system) and the buffering of the audio path, whose sum is the estimate of press
 * to speaker. Nothing is measured or logged in a release build.
 */
object SoundLatency {
    /** Event time of the last button press (`uptimeMillis` base), 0 before the first. */
    @Volatile
    private var keyEventMs = 0L

    /** Time the last button press reached the app's window. */
    @Volatile
    private var keyArrivedMs = 0L

    /** Frames per buffer of the device's output, as the system reports it. */
    private var frames = DEFAULT_FRAMES

    /** Sample rate of the device's output. */
    private var rateHz = DEFAULT_RATE_HZ

    /** Whether the device declares the low-latency audio feature. */
    private var lowLatency = false

    /** Reads what the audio system says about the output and starts watching the windows' key events. */
    fun install(app: Application) {
        if (!BuildConfig.DEBUG) return
        val audio = app.getSystemService(AudioManager::class.java)
        frames = audio.getProperty(AudioManager.PROPERTY_OUTPUT_FRAMES_PER_BUFFER)?.toIntOrNull() ?: DEFAULT_FRAMES
        rateHz = audio.getProperty(AudioManager.PROPERTY_OUTPUT_SAMPLE_RATE)?.toIntOrNull() ?: DEFAULT_RATE_HZ
        lowLatency = app.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_AUDIO_LOW_LATENCY)
        Log.i(TAG, "output: $frames frames at $rateHz Hz, low-latency feature=$lowLatency")
        app.registerActivityLifecycleCallbacks(Watcher())
    }

    /** A button press reached a window of the app. */
    internal fun keyArrived(event: KeyEvent) {
        if (event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0) return
        keyEventMs = event.eventTime
        keyArrivedMs = SystemClock.uptimeMillis()
    }

    /** Runs [start], which hands the sound to the audio system, and logs the latency line for [action]. */
    inline fun measure(action: String, start: () -> Unit) {
        if (!BuildConfig.DEBUG) return start()
        val before = SystemClock.uptimeMillis()
        start()
        report(action, before, SystemClock.uptimeMillis())
    }

    /** Writes the line of one sound: [before] and [after] bracket the call to the audio system. */
    fun report(action: String, before: Long, after: Long) {
        val event = keyEventMs
        if (event == 0L) return
        val pipeline = keyArrivedMs - event
        val app = before - keyArrivedMs
        val call = after - before
        val buffer = bufferMs(frames, rateHz)
        val total = pipeline + app + call + buffer
        Log.i(TAG, "$action: input=${pipeline}ms app=${app}ms call=${call}ms audio-buffers=${"%.1f".format(buffer)}ms total~${"%.1f".format(total)}ms")
    }

    /** Puts the timing wrapper on the window of every activity. */
    private class Watcher : Application.ActivityLifecycleCallbacks {
        /** The window's callback is wrapped so every button press is timed on arrival. */
        override fun onActivityCreated(activity: Activity, savedInstanceState: Bundle?) {
            val window = activity.window
            window.callback = Timing(window.callback)
        }

        /** Not needed. */
        override fun onActivityStarted(activity: Activity) = Unit

        /** Not needed. */
        override fun onActivityResumed(activity: Activity) = Unit

        /** Not needed. */
        override fun onActivityPaused(activity: Activity) = Unit

        /** Not needed. */
        override fun onActivityStopped(activity: Activity) = Unit

        /** Not needed. */
        override fun onActivitySaveInstanceState(activity: Activity, outState: Bundle) = Unit

        /** Not needed. */
        override fun onActivityDestroyed(activity: Activity) = Unit
    }

    /** A window callback that notes when a button press arrives and passes everything on. */
    private class Timing(private val inner: Window.Callback) : Window.Callback by inner {
        /** Notes the press, then lets the window handle it. */
        override fun dispatchKeyEvent(event: KeyEvent): Boolean {
            keyArrived(event)
            return inner.dispatchKeyEvent(event)
        }
    }
}
