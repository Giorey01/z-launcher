package dev.zlauncher.pcgames

/** What the user can do next after a refusal of the core, besides closing the message. */
enum class PcRefusalAction {
    /** Nothing more: close the message and go back to the form. */
    NONE,

    /** Go to Settings, PC page, where the missing client or folder is set. */
    OPEN_SETTINGS,

    /** Open the game that already has this exe. */
    OPEN_GAME,

    /** Choose among the executables the folder holds. */
    CHOOSE_EXE,

    /** Ask Shizuku for its permission (running, but the launcher may not use it yet). */
    REQUEST_SHIZUKU,

    /** Open the Shizuku app (its page to download when it is not installed). */
    OPEN_SHIZUKU,
}
