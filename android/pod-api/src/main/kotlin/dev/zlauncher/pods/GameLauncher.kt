package dev.zlauncher.pods

/**
 * The emulator that starts a game of the library with the user's settings (API 7): what a Pod needs to
 * write files the way that emulator reads them (a patch RetroArch applies by itself beside the game, say).
 */
data class GameLauncher(
    /** The emulator's id in the launcher's catalog (`retroarch`, `melonds`…). */
    val emulator: String,
    /** The launch profile's id of that emulator. */
    val profile: String,
    /** The RetroArch core's id, `null` for a standalone emulator. */
    val core: String?,
    /** The Android package the launch intent goes to. */
    val packageName: String,
)
