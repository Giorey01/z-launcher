package dev.zlauncher.pcgames

import java.io.File

/** What the in-app browser lets the user pick. */
enum class PcBrowseMode {
    /** A Windows executable (files ending in `.exe` are listed next to the folders). */
    EXE,

    /** A folder (only folders are listed). */
    FOLDER,
}

/** One row of the browser: a folder to enter or a file to pick. */
data class BrowserEntry(
    /** The name shown. */
    val name: String,
    /** Absolute path. */
    val path: String,
    /** A folder (A enters it) rather than a file (A picks it). */
    val isDirectory: Boolean,
)

/** Whether [name] is the name of a Windows executable (any letter case). */
fun isExeName(name: String): Boolean = name.endsWith(".exe", ignoreCase = true)

/**
 * What the browser shows for [dir] in [mode]: the folders first, then (in [PcBrowseMode.EXE]) the `.exe` files, each
 * group by name without regard to letter case; names starting with a dot are left out. `null` when the folder cannot
 * be read (no access, or it is gone).
 */
fun browserEntries(dir: File, mode: PcBrowseMode): List<BrowserEntry>? {
    val children = dir.listFiles() ?: return null
    val visible = children.filter { !it.name.startsWith('.') }
    val folders = visible.filter { it.isDirectory }
    val files = if (mode == PcBrowseMode.EXE) visible.filter { it.isFile && isExeName(it.name) } else emptyList()
    val byName = compareBy<File, String>(String.CASE_INSENSITIVE_ORDER) { it.name }
    return (folders.sortedWith(byName) + files.sortedWith(byName)).map { BrowserEntry(it.name, it.path, it.isDirectory) }
}

/**
 * The folder B goes up to from [dir]: its parent, or `null` (the list of [roots]) when [dir] is one of the roots or has
 * no parent.
 */
fun parentFolder(dir: File, roots: List<File>): File? =
    if (roots.any { it.path == dir.path }) null else dir.parentFile
