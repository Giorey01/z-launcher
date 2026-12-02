package dev.zlauncher.nav

/** Closes a dialog of the screen on top (a settings editor, the Pod screen, a game sheet), if one is open. */
internal fun AppViewModel.closedInside(top: Screen?): Boolean =
    (top == Screen.Settings && settings.closeEditor()) ||
        (top == Screen.PodManagement && podManager.dismissDialog()) ||
        (top == Screen.Settings && settings.pop()) ||
        (top is Screen.GameInfo && infoTabs.dismissDialog()) ||
        (top is Screen.PcBrowse && pcAdd.back())
