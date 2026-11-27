package dev.zlauncher.nav

/** What the hide entry of a game menu does: hides the game, or shows it again. */
enum class HideAction {
    /** The games are visible: the entry hides them. */
    HIDE,

    /** The games are hidden: the entry shows them again. */
    SHOW,
}

/**
 * The hide action for games listed in the folder [folderId] (`null` outside a folder). The core lists hidden games
 * only in the Hidden folder, so every game there is hidden and every game anywhere else is not: a selection never
 * mixes the two, and a hidden game is never offered "Hide" again.
 */
fun hideActionIn(folderId: String?): HideAction = if (folderId == HIDDEN_FOLDER) HideAction.SHOW else HideAction.HIDE
