package dev.zlauncher.saves

import java.io.File

/** The fewest folders a source path must have (`/storage/ABCD/Games` is three): a volume root or a top folder is not a game. */
private const val MIN_SOURCE_SEGMENTS = 3

/**
 * One placement of a game folder into a restricted folder (`docs/spec/pc-games.md` section 3.6), as the Shizuku file
 * service runs it. It is bound to the two paths of [begin] and offers no way to name any other, so even a launcher bug
 * cannot make the service copy or delete something else:
 * - the source must be outside `Android/data` and `Android/obb`, the target inside one of them and not yet there;
 * - neither contains the other; a path is absolute, normalised, with no `.` or `..`;
 * - the source is deleted only after a verified copy of this session, the target only if this session started copying it.
 */
class PlacementSession(private val tree: TreeFiles = TreeFiles()) {
    /** The folder being placed; `null` before [begin]. */
    private var source: File? = null

    /** Where it goes; `null` before [begin]. */
    private var target: File? = null

    /** The copy started (so the target is ours to clean up). */
    private var copyStarted = false

    /** The copy finished and every file matched (so the source may go). */
    private var copyDone = false

    /** Binds the session to [sourcePath] and [targetPath]; `INVALID` for paths it refuses, `NOT_FOUND` for no source, `IO` for a taken target. */
    fun begin(sourcePath: String, targetPath: String) {
        end()
        val misplaced = SavePaths.isRestricted(sourcePath) || !SavePaths.isRestricted(targetPath)
        val tooShort = sourcePath.split('/').count { it.isNotEmpty() } < MIN_SOURCE_SEGMENTS
        val nested = targetPath.startsWith("$sourcePath/") || sourcePath.startsWith("$targetPath/")
        refuse(acceptable(sourcePath) && acceptable(targetPath) && !misplaced && !tooShort && !nested, "INVALID")
        val from = File(sourcePath)
        val to = File(targetPath)
        refuse(from.isDirectory, "NOT_FOUND")
        refuse(!to.exists(), "IO")
        source = from
        target = to
    }

    /** Renames the source to the target, creating the folders above it; `false` when the system refuses (another volume), nothing changed. */
    fun rename(): Boolean {
        val (from, to) = bound()
        to.parentFile?.mkdirs()
        return from.renameTo(to) && !from.exists() && to.isDirectory
    }

    /** Copies the source to the target and compares every file. A failure leaves the target for [deleteTarget]. */
    fun copy() {
        val (from, to) = bound()
        copyStarted = true
        tree.copyVerified(from, to)
        copyDone = true
    }

    /** Deletes the source, once [copy] succeeded; `INVALID` before. */
    fun deleteSource() {
        val (from, _) = bound()
        if (!copyDone) throw FileFailure("INVALID")
        tree.deleteTree(from)
    }

    /** Deletes the target that [copy] started and did not finish; `INVALID` when no copy was started here or it finished. */
    fun deleteTarget() {
        val (_, to) = bound()
        if (!copyStarted || copyDone) throw FileFailure("INVALID")
        tree.deleteTree(to)
    }

    /** Forgets the placement. */
    fun end() {
        source = null
        target = null
        copyStarted = false
        copyDone = false
    }

    /** Fails with the service code [code] unless [ok]. */
    private fun refuse(ok: Boolean, code: String) {
        if (!ok) throw FileFailure(code)
    }

    /** The two paths of the session; `INVALID` before [begin]. */
    private fun bound(): Pair<File, File> {
        val from = source
        val to = target
        if (from == null || to == null) throw FileFailure("INVALID")
        return from to to
    }

    /** Whether [path] is absolute, normalised and free of `.`, `..` and empty segments. */
    private fun acceptable(path: String): Boolean {
        if (!path.startsWith("/") || path.endsWith("/") || path.contains('\u0000')) return false
        return path.drop(1).split('/').none { it.isEmpty() || it == "." || it == ".." }
    }
}
