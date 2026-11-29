package dev.zlauncher

import dev.zlauncher.core.nativecore.ShizukuState
import dev.zlauncher.pcgames.PlacementEnvironment
import dev.zlauncher.pcgames.PlacementFailure
import dev.zlauncher.pcgames.PlacementFiles

/** A privileged file service for the tests: it records what it is asked and fails where [failAt] says, with the given service code. */
internal class FakePlacementFiles(
    /** Whether the rename works. */
    val renames: Boolean = false,
    /** The step that fails and the code it fails with, `null` for none. */
    val failAt: Pair<String, String>? = null,
) : PlacementFiles {
    /** The calls, in order (`begin` carries its two paths). */
    val calls = mutableListOf<String>()

    /** Records [name] and fails when told to. */
    private fun step(name: String) {
        calls += name
        failAt?.let { (at, code) -> if (at == name) throw PlacementFailure(code) }
    }

    override fun begin(source: String, target: String) = step("begin $source $target")

    override fun rename(): Boolean = renames.also { step("rename") }

    override fun copy() = step("copy")

    override fun deleteSource() = step("deleteSource")

    override fun deleteTarget() = step("deleteTarget")

    override fun end() = step("end")
}

/** An environment with the given Shizuku state and service, no real Shizuku. */
internal class FakePlacementEnv(val state: ShizukuState, val files: PlacementFiles?) : PlacementEnvironment {
    override fun shizuku(): ShizukuState = state

    override fun files(): PlacementFiles? = files
}
