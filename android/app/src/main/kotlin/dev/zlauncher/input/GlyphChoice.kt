package dev.zlauncher.input

import android.view.KeyEvent
import dev.zlauncher.core.nativecore.ButtonGlyphs
import dev.zlauncher.ui.glyphs.GlyphFamily
import dev.zlauncher.ui.glyphs.GlyphStyle
import dev.zlauncher.core.nativecore.GlyphFamily as CoreFamily

/** The family the core detected, in the types of the UI module. */
fun CoreFamily.toPad(): GlyphFamily = when (this) {
    CoreFamily.XBOX -> GlyphFamily.XBOX
    CoreFamily.PLAYSTATION -> GlyphFamily.PLAYSTATION
    CoreFamily.NINTENDO -> GlyphFamily.NINTENDO
}

/**
 * The style of the hints: the family the user picked, or [detected] (the controller used last) on Automatic, where a
 * Nintendo pad confirms with the bottom button. Only the explicit Nintendo (labels) choice swaps A with B and X with Y.
 */
fun resolveGlyphStyle(setting: ButtonGlyphs, detected: GlyphFamily): GlyphStyle = when (setting) {
    ButtonGlyphs.AUTOMATIC -> GlyphStyle(detected)
    ButtonGlyphs.XBOX -> GlyphStyle(GlyphFamily.XBOX)
    ButtonGlyphs.PLAY_STATION -> GlyphStyle(GlyphFamily.PLAYSTATION)
    ButtonGlyphs.NINTENDO -> GlyphStyle(GlyphFamily.NINTENDO)
    ButtonGlyphs.NINTENDO_LABELS -> GlyphStyle(GlyphFamily.NINTENDO, confirmByLabel = true)
}

/** The key code a button press becomes when the Nintendo labels are followed: A and B swap, X and Y swap. */
fun swapFaceButtons(keyCode: Int): Int = when (keyCode) {
    KeyEvent.KEYCODE_BUTTON_A -> KeyEvent.KEYCODE_BUTTON_B
    KeyEvent.KEYCODE_BUTTON_B -> KeyEvent.KEYCODE_BUTTON_A
    KeyEvent.KEYCODE_BUTTON_X -> KeyEvent.KEYCODE_BUTTON_Y
    KeyEvent.KEYCODE_BUTTON_Y -> KeyEvent.KEYCODE_BUTTON_X
    else -> keyCode
}

/** [event] with the face buttons swapped when [style] asks for it, else [event] itself. */
fun KeyEvent.withStyle(style: GlyphStyle): KeyEvent {
    val swapped = swapFaceButtons(keyCode)
    if (!style.swapsKeys || swapped == keyCode) return this
    return KeyEvent(downTime, eventTime, action, swapped, repeatCount, metaState, deviceId, scanCode, flags, source)
}
