package dev.zlauncher.pods

/** The permission a Pod declares in its manifest to call [PodHost.addPcGame] (API 5). */
const val PERMISSION_PC_GAMES_ADD: String = "pc_games.add"

/**
 * Asks the launcher to add a portable Windows game to the "PC" folder, through the same pipeline as the "Add game"
 * button (`docs/spec/pc-games.md` §2): examine the folder, place it where the client wants it, register it, write the
 * game's file, rescan.
 */
data class PcGameAddRequest(
    /** The game folder (absolute path). */
    val folder: String,
    /** The exe to run, a path inside [folder]; `null` lets the launcher pick when the folder holds one candidate. */
    val exe: String? = null,
    /** The title; `null` or blank gives the cleaned name of the folder. */
    val title: String? = null,
    /** The client (an emulator id, for example `droiddeck`); `null` is the user's default client of the settings. */
    val client: String? = null,
)

/** An executable of a game folder that can be the game, offered with the code [PcGameCodes.AMBIGUOUS_EXECUTABLE]. */
data class PcGameCandidate(
    /** Absolute path; pass it back as [PcGameAddRequest.exe]. */
    val path: String,
    /** Path inside the game folder, with `/` separators. */
    val relative: String,
    /** 32 or 64. */
    val bits: Int,
    /** `x86`, `x64`, `arm64` or `other`. */
    val machine: String,
)

/** The answer to [PodHost.addPcGame]: the game is in, or nothing was added and a stable code says why. */
sealed interface PcGameAddResult {
    /** The game is in the library; [gameId] is its id (the one of [dev.zlauncher.core.nativecore.GameEntry.id]). */
    data class Added(val gameId: Long) : PcGameAddResult

    /**
     * Nothing was added. [code] is one of [PcGameCodes] (a launcher newer than the Pod may add more: treat an unknown
     * code as a failure). [candidates] is filled for `ambiguous_executable`, [gameId] for `already_added`, [exe] for
     * `needs_client_id`.
     *
     * Compatibility: [exe] was added after the first API 5 as a fourth constructor parameter. A Pod only reads this class,
     * and `getCode`, `getCandidates`, `getGameId`, `component1..3` are unchanged, so a Pod compiled before keeps working;
     * the three-parameter constructor is kept for code that builds one (tests). `copy` and `componentN` are not for Pods.
     */
    data class Refused(
        val code: String,
        val candidates: List<PcGameCandidate> = emptyList(),
        val gameId: Long? = null,
        val exe: String? = null,
    ) : PcGameAddResult {
        /** The constructor of the first API 5, without [exe]. */
        constructor(code: String, candidates: List<PcGameCandidate>, gameId: Long?) : this(code, candidates, gameId, null)
    }
}

/**
 * The refusal codes of [PodHost.addPcGame]: the core's (`docs/spec/pc-games.md` §6) and two of the host; `NO_CONTAINER`,
 * `OUTSIDE_DRIVES`, `NEEDS_CLIENT_ID` and `BAD_CLIENT_ID` were added in API 5 after its first release (additive), and so were
 * `SHIZUKU_NOT_INSTALLED`, `SHIZUKU_NOT_RUNNING` and `SHIZUKU_NO_PERMISSION`.
 */
object PcGameCodes {
    /** No exe that can be the game in the folder. */
    const val NO_EXECUTABLE: String = "no_executable"

    /** Several candidates: pick one and ask again with [PcGameAddRequest.exe]. */
    const val AMBIGUOUS_EXECUTABLE: String = "ambiguous_executable"

    /** The chosen file is not a Windows executable. */
    const val NOT_PE: String = "not_pe"

    /** No client was given and the user has no default one (or it is not installed). */
    const val CLIENT_MISSING: String = "client_missing"

    /** The client is unknown or has no way to import a game. */
    const val CLIENT_UNSUPPORTED: String = "client_unsupported"

    /** The client needs a games folder and the user has not set it (Settings, Library, PC games). */
    const val STORAGE_NOT_SET: String = "storage_not_set"

    /** The client's games folder cannot be written. */
    const val STORAGE_UNREACHABLE: String = "storage_unreachable"

    /** Moving or copying the folder failed. */
    const val MOVE_FAILED: String = "move_failed"

    /** The exe is already in the library; [PcGameAddResult.Refused.gameId] is that game. */
    const val ALREADY_ADDED: String = "already_added"

    /**
     * The client runs games in a container (WinNative, Winlator) and the user has set none as the default
     * (Settings, Library, PC games).
     */
    const val NO_CONTAINER: String = "no_container"

    /**
     * The client cannot see the game folder: it is under none of the client's drives and there is no games folder
     * under one to move it to.
     */
    const val OUTSIDE_DRIVES: String = "outside_drives"

    /**
     * The client gives each game an id the user can only read in the client (GameHub Lite) and the call had none; nothing
     * was added. [PcGameAddResult.Refused.exe] is the exe the user has to pick in the client; call
     * [PodHost.addPcGame] with the overload that takes the id once the user has it.
     */
    const val NEEDS_CLIENT_ID: String = "needs_client_id"

    /** The id of the client passed to [PodHost.addPcGame] is empty, has a blank in it or is too long. */
    const val BAD_CLIENT_ID: String = "bad_client_id"

    /**
     * The client's games folder is inside `Android/data`, which only Shizuku can write, and Shizuku is not installed
     * (it is optional); nothing was added or moved.
     */
    const val SHIZUKU_NOT_INSTALLED: String = "shizuku_not_installed"

    /** Same, and Shizuku is installed but not running; the user has to start it. */
    const val SHIZUKU_NOT_RUNNING: String = "shizuku_not_running"

    /** Same, and Shizuku is running but the launcher has no permission from it; the user can grant it in the launcher. */
    const val SHIZUKU_NO_PERMISSION: String = "shizuku_no_permission"

    /** Host: the Pod did not declare [PERMISSION_PC_GAMES_ADD] in its manifest. */
    const val PERMISSION_DENIED: String = "permission_denied"

    /** Host: the core failed for a reason that is not a refusal (database, disk). */
    const val CORE_ERROR: String = "core_error"
}
