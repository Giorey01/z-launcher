package dev.zlauncher.nav

import androidx.annotation.StringRes
import dev.zlauncher.core.nativecore.Candidate
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.LaunchIntent

/** A screen above the Home. The Home itself is the root and is not in the stack. */
sealed interface Screen {
    /** The folder of one platform: its games. */
    data class Platform(
        /** Canonical platform id. */
        val id: String,
        /** English platform name. */
        val name: String,
    ) : Screen

    /** The list of installed apps. */
    data object Drawer : Screen

    /** The choice of an emulator for the game in [AppViewModel.choice]. */
    data object Picker : Screen

    /** The settings (the main part on the hero display in the dual-screen mode). */
    data object Settings : Screen

    /** The screen of a Pod of this build. */
    data class Pod(
        /** The Pod's id. */
        val id: String,
        /** The destination route within the Pod. */
        val route: dev.zlauncher.pods.PodRoute = dev.zlauncher.pods.PodRoute(),
    ) : Screen

    /** The Pod management and store screen (§11). */
    data object PodManagement : Screen

    /** The game search screen across all platforms (RF-16). */
    data object Search : Screen

    /** The Info tab of a game: details, play time, trailer and screenshots. */
    data class GameInfo(
        /** The game. */
        val game: GameEntry,
    ) : Screen

    /** The name of a manual folder, typed with the gamepad keyboard: a new folder or a rename. */
    data class FolderName(
        /** The folder to rename, `null` for a new one. */
        val renameId: Long?,
        /** The name the screen opens with. */
        val initial: String,
        /** Games to put in the new folder once it exists. */
        val thenAdd: List<Long> = emptyList(),
        /** With [thenAdd]: the manual folder they leave (a move), `null` for a plain add. */
        val thenMoveFrom: Long? = null,
    ) : Screen

    /** The in-app browser that picks an exe to add as a PC game, or a client's games storage folder. */
    data class PcBrowse(
        /** What the pick is for. */
        val purpose: dev.zlauncher.pcgames.PcPurpose,
    ) : Screen

    /** The editing of a game's data: title, description and the art shown (RF-20, RF-22). */
    data class EditGame(
        /** The game. */
        val game: GameEntry,
    ) : Screen

    /** A text of a game typed with the gamepad keyboard; saving makes it the user's, blank goes back to the scraped one. */
    data class EditGameText(
        /** The game. */
        val game: GameEntry,
        /** Which text. */
        val field: GameTextField,
        /** The text the screen opens with. */
        val initial: String,
    ) : Screen

    /** The consoles an Android app (a recomp or port) can be filed under. */
    data class ConsolePicker(
        /** Package of the app. */
        val packageName: String,
        /** Label of the app, used as the game's title. */
        val label: String,
    ) : Screen
}

/** A text of a game the user can write over the scraped one. */
enum class GameTextField {
    /** The title shown everywhere. */
    TITLE,

    /** The description on the Info tab. */
    DESCRIPTION,
}

/** A menu floating over the Home. At most one is open. */
sealed interface Overlay {
    /** The Y menu of a game: preview on the left, entries on the right. */
    data class GameMenu(
        /** The game the menu is about. */
        val game: GameEntry,
        /** Focus key of the tile that opened it, to give the focus back on close. */
        val originKey: String,
        /** Opened by the first launch of a game with native versions: it shows only how to start the game. */
        val runner: Boolean = false,
    ) : Overlay

    /** The sort orders of the folder on screen. */
    data object SortMenu : Overlay

    /** What can be done to the games selected in the grid. */
    data object SelectionMenu : Overlay

    /**
     * The Y menu of a folder on the Home: open it; a manual folder also renames and deletes, a Smart Folder leaves the
     * Home, a console is scanned again alone.
     */
    data class FolderMenu(
        /** The folder. */
        val folder: dev.zlauncher.core.nativecore.PlatformEntry,
    ) : Overlay

    /** The status panel (RF-68): the status pill unfolded downward at the top right corner into toggles, sliders and notifications. */
    data object StatusPanel : Overlay

    /** The social panel (LB, RF-69): the Steam friends, read only. */
    data object SocialPanel : Overlay

    /** The Start menu: Apps, Sort, Settings. */
    data object StartMenu : Overlay

    /** The Y menu of an app in the drawer: pin to the dock, file under a console. */
    data class AppMenu(
        /** Package of the app. */
        val packageName: String,
        /** Label of the app. */
        val label: String,
        /** Whether the app is pinned to the dock. */
        val pinned: Boolean,
    ) : Overlay
}


/** What the hero area (the big screen of the dual mode, the top part of the single mode) shows. */
sealed interface HeroTarget {
    /** Nothing focused that has art: the wallpaper alone. */
    data object None : HeroTarget

    /** The focused platform folder. */
    data class Platform(
        /** Canonical platform id. */
        val id: String,
        /** English platform name. */
        val name: String,
    ) : HeroTarget

    /** The focused game. */
    data class Game(
        /** The game. */
        val game: GameEntry,
    ) : HeroTarget
}

/** What the app asks the activity to do (the activity owns the `Context` that starts things). */
sealed interface UiEvent {
    /** Start an emulator with this intent. */
    data class StartGame(
        /** The intent the core planned. */
        val intent: LaunchIntent,
        /** Display to start it on, `null` for the one the settings choose. */
        val displayId: Int? = null,
        /** The game, shown on the other display while it runs. */
        val game: GameEntry? = null,
        /** The screen chosen for the game or its console, over the `launch_screen` setting; `null` for the setting. */
        val screen: dev.zlauncher.core.nativecore.LaunchScreen? = null,
    ) : UiEvent

    /** Start an installed app. */
    data class StartApp(
        /** Package of the app. */
        val packageName: String,
    ) : UiEvent
}

/** A translated message, shown for a few seconds. [args] fill the placeholders of the string. */
data class UiMessage(
    /** String resource (unused when [literal] is set). */
    @StringRes val res: Int,
    /** Values for the placeholders. */
    val args: List<String> = emptyList(),
    /** A text already in the user's language, from a Pod's notice (RF-80); it replaces [res]. */
    val literal: String? = null,
) {
    /** The kinds of message. */
    companion object {
        /** A message that is a text already written, which a Pod hands over. */
        fun literal(text: String): UiMessage = UiMessage(0, emptyList(), text)
    }
}

/** A game waiting for the user to pick an emulator. */
data class Choice(
    /** The game to launch after the pick. */
    val game: GameEntry,
    /** Installed emulators that can launch it, preferred first. */
    val candidates: List<Candidate>,
    /** The pick is for this game only (from its Info), not the platform's default, and nothing is launched. */
    val forGame: Boolean = false,
)

/** What the app shows before the Home is ready. */
enum class Boot {
    /** Reading whether the setup was done. */
    Loading,

    /** The setup (onboarding) is shown. */
    Onboarding,

    /** The Home and its screens are shown. */
    Ready,
}

/** Id of the Apps Smart Folder. */
const val APPS_FOLDER = "@apps"

/** Id of the Hidden Smart Folder (from the core); it lists the hidden games in both library modes. */
const val HIDDEN_FOLDER = "@hidden"

/** Id of the Emulators Smart Folder. */
const val EMULATORS_FOLDER = "@emulators"

/** Prefix of the id of a manual folder. */
const val MANUAL_FOLDER_PREFIX = "@folder:"

/** Whether this is the folder of Apps or of Emulators, which lists apps and not games. */
fun Screen.isAppFolder(): Boolean = this is Screen.Platform && (id == APPS_FOLDER || id == EMULATORS_FOLDER)

/** The row id of a manual folder from its Home id, `null` for any other folder. */
fun manualFolderId(folderId: String?): Long? = folderId?.takeIf { it.startsWith(MANUAL_FOLDER_PREFIX) }
    ?.removePrefix(MANUAL_FOLDER_PREFIX)?.toLongOrNull()
