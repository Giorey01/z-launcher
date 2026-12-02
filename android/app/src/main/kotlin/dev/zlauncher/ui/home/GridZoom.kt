package dev.zlauncher.ui.home

import android.view.KeyEvent
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.lifecycle.viewModelScope
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.GridZoomRange
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.core.nativecore.gridColumns
import dev.zlauncher.core.nativecore.gridLevelForPinch
import dev.zlauncher.core.nativecore.gridStepLevel
import dev.zlauncher.core.nativecore.gridZoomRange
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.theme.LocalZTheme
import kotlinx.coroutines.launch

/** Values the focus restorer's tick advances by per resume, so a zoom level can be added to it without a clash. */
private const val TICK_SPAN = 16

/** Levels a zoom button press moves. */
private const val BUTTON_STEP = 1

/** [this] as the byte the core takes for a level (what is out of a byte is held to its ends; the core clamps to the levels). */
private fun Int.asLevel(): UByte = coerceIn(0, UByte.MAX_VALUE.toInt()).toUByte()

/** The grid of the dual-screen grid display at zoom [level]: the columns the core gives that level, no single row. */
fun dualGridSpec(level: Int): GridSpec {
    val columns = gridColumns(level.asLevel())
    return GridSpec(platformColumns = columns.folders.toInt(), gameColumns = columns.games.toInt())
}

/** The level a pinch that started at [start] ends on when the fingers' spread changed by [scale] (the core decides). */
fun pinchLevel(start: Int, scale: Float): Int =
    gridLevelForPinch(start.asLevel(), scale).toInt()

/** The level [delta] steps from [level], held to the range (negative is closer). */
fun steppedLevel(level: Int, delta: Int): Int =
    gridStepLevel(level.asLevel(), delta.coerceIn(-STEP_LIMIT, STEP_LIMIT).toByte()).toInt()

/** Largest step the core is asked for at once (a byte holds it with room to spare). */
private const val STEP_LIMIT = 100

/** The scale the grid is drawn at while the fingers are down: [scale] held to the range of [range]. */
fun previewScale(scale: Float, range: GridZoomRange): Float = scale.coerceIn(range.previewMin, range.previewMax)

/** Levels the zoom button of [keyCode] moves (R2 closer, L2 farther); `null` for any other key. */
fun zoomDelta(keyCode: Int): Int? = when (keyCode) {
    KeyEvent.KEYCODE_BUTTON_R2 -> -BUTTON_STEP
    KeyEvent.KEYCODE_BUTTON_L2 -> BUTTON_STEP
    else -> null
}

/** [arranged] when it holds exactly the [keys] (the core's answer for them), else [keys] as they are. */
fun usableOrder(arranged: List<String>, keys: List<String>): List<String> =
    if (arranged.size == keys.size && arranged.toSet() == keys.toSet()) arranged else keys

/** The zoom level now (1 until the theme is loaded, which is never when the Home is on screen). */
val AppViewModel.gridZoomLevelNow: Int
    get() = zl.themeStore.theme.value?.settings?.gridZoomLevel?.toInt() ?: 1

/**
 * Moves the zoom of the Home grid to [level] (held to the range) and plays the zoom sound; [onSettled] runs once the
 * new theme is in place, or the change failed. Does nothing when the level is the same.
 */
fun AppViewModel.zoomGridTo(level: Int, onSettled: () -> Unit = {}) {
    val now = gridZoomLevelNow
    val next = steppedLevel(level, 0)
    if (next == now) {
        onSettled()
        return
    }
    play(if (next < now) SoundAction.GRID_ZOOM_IN else SoundAction.GRID_ZOOM_OUT)
    viewModelScope.launch {
        try {
            zl.core.call { it.setGridZoomLevel(next.toUByte()) }
            reloadTheme()
        } catch (e: CoreException) {
            message = e.toMessage()
        } finally {
            onSettled()
        }
    }
}

/** Moves the zoom [delta] levels from where it is (negative is closer); the zoom buttons of the pad call this. */
fun AppViewModel.zoomGridBy(delta: Int) = zoomGridTo(steppedLevel(gridZoomLevelNow, delta))

/**
 * Follows a two-finger pinch: [onChange] gets the ratio of the fingers' spread now to when the second finger came
 * down while they are moving, [onEnd] gets the last ratio when they lift. Only a gesture with two fingers is consumed,
 * so taps, long presses and one-finger scrolls reach the tiles as before.
 */
suspend fun PointerInputScope.detectPinch(onChange: (Float) -> Unit, onEnd: (Float) -> Unit) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        var start = 0f
        var ratio = 1f
        var pinching = false
        do {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            val down = event.changes.filter { it.pressed }
            if (down.size >= 2) {
                val spread = (down[0].position - down[1].position).getDistance()
                if (!pinching) {
                    pinching = true
                    start = spread
                } else if (start > 0f) {
                    ratio = spread / start
                    onChange(ratio)
                }
                event.changes.forEach { it.consume() }
            }
        } while (event.changes.any { it.pressed })
        if (pinching) onEnd(ratio)
    }
}

/**
 * Pinch to zoom the Home grid (RF-23, RF-39): the grid follows the fingers by scaling, and the level changes once, to
 * the nearest one, when they lift. The preview stays until the new level is drawn, so the grid does not jump back.
 */
@Composable
fun Modifier.gridPinchZoom(app: AppViewModel): Modifier {
    val level = LocalZTheme.current.settings.gridZoomLevel.toInt()
    val range = remember { gridZoomRange() }
    var scale by remember { mutableFloatStateOf(1f) }
    val latest by rememberUpdatedState(level)
    LaunchedEffect(level) { scale = 1f }
    return pointerInput(app) {
        detectPinch(
            onChange = { scale = previewScale(it, range) },
            onEnd = { app.zoomGridTo(pinchLevel(latest, it)) { scale = 1f } },
        )
    }.graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

/**
 * The Home items [keys] (folder and widget keys) in the order saved for [level]; the order they are given in until
 * the core answers, and again if the core fails.
 */
@Composable
fun rememberArrangedKeys(app: AppViewModel, level: Int, keys: List<String>): List<String> {
    val arranged by produceState(keys, level, keys) {
        value = try {
            app.zl.core.call { it.arrangedHome(level.toUByte(), keys) }
        } catch (ignored: CoreException) {
            keys
        }
    }
    return usableOrder(arranged, keys)
}

/** A tick that changes when the zoom [level] does as well as when [resumeTick] does, to put the focus back after a zoom. */
fun zoomRestoreTick(resumeTick: Int, level: Int): Int = resumeTick * TICK_SPAN + level
