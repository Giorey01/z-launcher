package dev.zlauncher.input

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import dev.zlauncher.core.nativecore.stickTuning

/** How often the held stick is looked at to see whether a repeat is due, in ms (finer than the repeat rate). */
private const val TICK_MS = 10L

/**
 * Moves the focus with the left stick, explicitly: the axes of the motion events become D-pad key events (down, the
 * repeats of a held key, up) sent through [send], so the screens cannot tell a stick from a D-pad and do not depend
 * on Android turning one into the other. Dead zone and repeat timing come from the core's configuration.
 */
class StickInput(private val send: (KeyEvent) -> Unit) {
    /** The tuning of the core. */
    private val tuning = stickTuning()

    /** Decides the presses and repeats. */
    private val repeater = StickRepeater(tuning.press, tuning.release, tuning.repeatDelayMs.toLong(), tuning.repeatRateMs.toLong())

    /** Posts the ticks on the main thread. */
    private val handler = Handler(Looper.getMainLooper())

    /** Time of the first press of the held direction, the `downTime` of its events. */
    private var downTime = 0L

    /** The device of the last motion, for the events sent on its behalf. */
    private var deviceId = 0

    /** Looks at the held stick and sends a repeat when it is due. */
    private val tick = object : Runnable {
        /** One look. */
        override fun run() {
            repeater.onTick(SystemClock.uptimeMillis())?.let(::emit)
            if (repeater.held != null) handler.postDelayed(this, TICK_MS)
        }
    }

    /** A joystick motion: feeds the left stick to the repeater. Other motions are ignored. */
    fun onMotion(event: MotionEvent) {
        val isStick = event.source and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
        if (!isStick || event.actionMasked != MotionEvent.ACTION_MOVE) return
        deviceId = event.deviceId
        val now = SystemClock.uptimeMillis()
        val steps = repeater.onAxes(event.getAxisValue(MotionEvent.AXIS_X), event.getAxisValue(MotionEvent.AXIS_Y), now)
        if (steps.isNotEmpty() && repeater.held != null) {
            handler.removeCallbacks(tick)
            handler.postDelayed(tick, TICK_MS)
        }
        steps.forEach(::emit)
    }

    /** The window lost the focus or went away: whatever is held is released. */
    fun reset() {
        handler.removeCallbacks(tick)
        repeater.reset().forEach(::emit)
    }

    /** Sends the key event of a step. */
    private fun emit(step: StickStep) {
        val now = SystemClock.uptimeMillis()
        when (step) {
            is StickStep.Press -> {
                downTime = now
                send(key(now, KeyEvent.ACTION_DOWN, step.keyCode, 0))
            }
            is StickStep.Repeat -> send(key(now, KeyEvent.ACTION_DOWN, step.keyCode, step.count))
            is StickStep.Release -> send(key(now, KeyEvent.ACTION_UP, step.keyCode, 0))
        }
    }

    /** A D-pad key event from the gamepad that moved. */
    private fun key(now: Long, action: Int, keyCode: Int, repeat: Int) = KeyEvent(
        downTime, now, action, keyCode, repeat, 0, deviceId, 0, 0, InputDevice.SOURCE_GAMEPAD or InputDevice.SOURCE_DPAD,
    )
}
