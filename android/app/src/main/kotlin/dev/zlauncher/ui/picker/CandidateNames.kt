package dev.zlauncher.ui.picker

import dev.zlauncher.core.nativecore.Candidate

/**
 * The name a screen shows for a way to launch: the profile's own name when one app has two of them (GameHub Lite and
 * GameHub Lite Local), else the emulator's.
 */
val Candidate.shownName: String get() = variant ?: emulatorName
