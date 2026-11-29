package dev.zlauncher.saves.shizuku;

/**
 * The file service the launcher runs through Shizuku, with the rights of Shizuku's server, to reach the
 * folders under Android/data (docs/spec/saves.md section 4). Entries travel as text lines
 * "name TAB D or F TAB size TAB mtime"; a failure is an IllegalStateException whose message is the code
 * NOT_FOUND, DENIED, IO or INVALID.
 *
 * The placement calls (docs/spec/pc-games.md section 5) put a whole game folder into a client's folder under
 * Android/data. They take no path but the two of placeBegin, so the service can touch nothing else.
 */
interface IFileService {
    /** Stops the service process (the transaction code Shizuku reserves for it). */
    void destroy() = 16777114;

    /** The direct children of [dir], one line each. */
    List<String> list(String dir) = 1;

    /** The line of the entry at [path], or an empty text when there is none. */
    String stat(String path) = 2;

    /** Up to [max] bytes of the file from [offset]; empty at the end. */
    byte[] read(String path, long offset, int max) = 3;

    /** Starts a temporary file next to [path]. */
    void writeBegin(String path) = 4;

    /** Appends [bytes] to the temporary file of [path]. */
    void writeChunk(String path, in byte[] bytes) = 5;

    /** Puts the temporary file in place of [path]; sets its time when [mtimeMs] is positive. */
    void writeFinish(String path, long mtimeMs) = 6;

    /** Drops the temporary file of [path]. */
    void writeAbort(String path) = 7;

    /** Removes the file at [path]; a missing one is not an error. */
    void remove(String path) = 8;

    /**
     * Starts a placement of the folder [source] (shared storage, outside Android/data and Android/obb) at [target] (inside
     * one of them, not existing yet). INVALID for paths the service refuses, NOT_FOUND for a missing source, IO for a taken target.
     */
    void placeBegin(String source, String target) = 9;

    /** Renames the source to the target (same volume only); false when the system refuses, nothing changed. */
    boolean placeRename() = 10;

    /** Copies the source to the target, creating the folders above it, and compares every file with its copy. */
    void placeCopy() = 11;

    /** Deletes the source; only after placeCopy succeeded. */
    void placeDeleteSource() = 12;

    /** Deletes the target a failed placeCopy left behind; never a target the placement did not create. */
    void placeDeleteTarget() = 13;

    /** Forgets the placement. */
    void placeEnd() = 14;
}
