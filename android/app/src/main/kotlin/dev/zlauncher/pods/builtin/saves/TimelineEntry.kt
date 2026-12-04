package dev.zlauncher.pods.builtin.saves

import dev.zlauncher.core.nativecore.SaveScope
import dev.zlauncher.core.nativecore.SaveVersion

/** A version with the place it is a copy of. */
data class TimelineEntry(
    /** The place. */
    val scope: SaveScope,
    /** The version. */
    val version: SaveVersion,
)

/** The places worth showing for a game: those that hold files or versions, and those out of reach. */
fun visibleScopes(scopes: List<SaveScope>): List<SaveScope> =
    scopes.filter { it.files.isNotEmpty() || it.versions.isNotEmpty() || it.unreachable != null }

/** Whether [scope] can be copied now: it is reachable and holds files. */
fun readable(scope: SaveScope): Boolean = scope.unreachable == null && scope.files.isNotEmpty()

/** The versions of every place of a game in one list, the latest first. */
fun timeline(scopes: List<SaveScope>): List<TimelineEntry> =
    scopes.flatMap { s -> s.versions.map { TimelineEntry(s, it) } }
        .sortedWith(compareByDescending<TimelineEntry> { it.version.createdAt }.thenByDescending { it.version.id })
