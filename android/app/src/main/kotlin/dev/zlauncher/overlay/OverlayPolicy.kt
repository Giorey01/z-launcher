package dev.zlauncher.overlay

/** Where the overlays of a game are drawn (`docs/spec/overlay.md` §3). */
enum class SurfaceKind {
    /** Nowhere: overlays are off, none is on, or the only surface left needs a permission that was not given. */
    NONE,

    /** The free display of a dual-screen handheld, as a dashboard. */
    SECOND_SCREEN,

    /** A bubble and a sheet over the game, on the display the game runs on. */
    FLOATING,
}

/** What decides the surface for the game that has just started. */
data class SurfaceInputs(
    /** The master switch of the overlays. */
    val enabled: Boolean,
    /** How many overlays are on and declared by a Pod that is installed. */
    val activeOverlays: Int,
    /** Two or more displays are in use and the screen mode is the dual one. */
    val dualScreen: Boolean,
    /** The game's platform uses both screens (DS, 3DS, Wii U), so no display is free. */
    val usesBothScreens: Boolean,
    /** The user granted "display over other apps". */
    val canDrawOver: Boolean,
)

/**
 * The surface for a game (§4): the second display when the handheld has two and the game leaves one free, otherwise the
 * bubble over the game, which needs the permission; without it nothing is drawn.
 */
fun chooseSurface(inputs: SurfaceInputs): SurfaceKind = when {
    !inputs.enabled || inputs.activeOverlays == 0 -> SurfaceKind.NONE
    inputs.dualScreen && !inputs.usesBothScreens -> SurfaceKind.SECOND_SCREEN
    inputs.canDrawOver -> SurfaceKind.FLOATING
    else -> SurfaceKind.NONE
}
