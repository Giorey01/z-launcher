package dev.zlauncher.input

import android.content.res.Resources
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import dev.zlauncher.core.nativecore.stickTuning
import dev.zlauncher.ui.pad.StickScroll

/** How often the held stick is looked at to see whether a repeat is due, in ms (finer than the repeat rate). */
private const val TICK_MS = 10L

/** How often a leaning right stick scrolls, in ms (one frame at 60 Hz). */
private const val SCROLL_TICK_MS = 16L

/**
 * Moves the focus with the left stick, explicitly: the axes of the motion events become D-pad key events (down, the
 * repeats of a held key, up) sent through [send], so the screens cannot tell a stick from a D-pad and do not depend
 * on Android turning one into the other. The right stick scrolls the content registered with [StickScroll] (a
 * description, a long text) without moving the focus. Dead zones, repeat timing and speed come from the core's
 * configuration.
 */
class StickInput(private val send: (KeyEvent) -> Unit) {
    /** The tuning of the core. */
    private val tuning = stickTuning()

    /** Decides the presses and repeats. */
    private val repeater = StickRepeater(tuning.press, tuning.release, tuning.repeatDelayMs.toLong(), tuning.repeatRateMs.toLong())

    /** Turns the right stick into a scrolling speed. */
    private val scroller = StickScroller(tuning.scrollDeadZone, tuning.scrollMaxDpPerS, tuning.scrollCurve)

    /** The vertical lean of the right stick now. */
    private var scrollLean = 0f

    /** When the last scroll step was made. */
    private var scrolledAt = 0L

    /** Scrolls while the right stick leans, one step a frame. */
    private val scrollTick = object : Runnable {
        /** One step. */
        override fun run() {
            val now = SystemClock.uptimeMillis()
            val dp = scroller.step(scrollLean, now - scrolledAt)
            scrolledAt = now
            if (dp == 0f) return
            StickScroll.scrollBy(dp * Resources.getSystem().displayMetrics.density)
            handler.postDelayed(this, SCROLL_TICK_MS)
        }
    }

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
        onRightStick(event)
    }

    /** The right stick's vertical lean: starts the scrolling when it leaves the dead zone. */
    private fun onRightStick(event: MotionEvent) {
        val device = event.device
        // Pads report the right stick's vertical axis as RZ (most) or RY (some); a pad without RZ uses RY.
        val axis = if (device == null || device.getMotionRange(MotionEvent.AXIS_RZ) != null) MotionEvent.AXIS_RZ else MotionEvent.AXIS_RY
        val wasIdle = scroller.speed(scrollLean) == 0f
        scrollLean = event.getAxisValue(axis)
        if (wasIdle && scroller.speed(scrollLean) != 0f) {
            scrolledAt = SystemClock.uptimeMillis()
            handler.removeCallbacks(scrollTick)
            handler.postDelayed(scrollTick, SCROLL_TICK_MS)
        }
    }

    /** The window lost the focus or went away: whatever is held is released. */
    fun reset() {
        handler.removeCallbacks(tick)
        handler.removeCallbacks(scrollTick)
        scrollLean = 0f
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
