package dev.zlauncher.pods.builtin.saves

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Save
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.pods.PodSlot

/**
 * What the screens of the saves vault ask the back key to do first: close their open dialog. The launcher's back
 * handling calls [dismiss] before it leaves the screen; the screens set [handler] while they are shown.
 */
object SavesBack {
    /** Closes the open dialog and returns `true`, or returns `false` when there is none. */
    @Volatile
    var handler: (() -> Boolean)? = null

    /** Lets the screen close its dialog; `true` when it did. */
    fun dismiss(): Boolean = handler?.invoke() == true
}

/**
 * The built-in Saves Pod (RF-33, RF-57..60, RF-81): a tab in the game's sheet and the Vault in the Start menu. It uses
 * the same contract as an external Pod; the files are reached through the core, which asks the app for them.
 */
class SavesPod : Pod {
    override val id: String = ID
    override val icon: ImageVector = Icons.Rounded.Save

    override fun title(context: Context): String = context.getString(R.string.saves_title)

    override fun slots(context: Context): List<PodSlot> = slotsLabeled(title(context), context.getString(R.string.saves_manage))

    /** The slots of the Pod, named [label], with [manage] in a game's menu (the app gives both in its language). */
    internal fun slotsLabeled(label: String, manage: String = label): List<PodSlot> = listOf(
        PodSlot.StartMenu(label, Icons.Rounded.Save, PodRoute("main")),
        PodSlot.GameActions(manage, Icons.Rounded.Save, routeForGame = ::gameRoute),
        PodSlot.GameTab(label, content = { host, game -> SavesTab(host, game) }),
    )

    @Composable
    override fun Content(host: PodHost, route: PodRoute) {
        val id = route.args[ARG_GAME]?.toLongOrNull()
        if (route.screen == SCREEN_GAME && id != null) {
            SavesOfGame(host, id, SavesTitle(route.args[ARG_TITLE].orEmpty(), route.args[ARG_CONSOLE].orEmpty()))
        } else {
            SavesVault(host)
        }
    }

    /** The screen of the saves of [game]. */
    private fun gameRoute(game: GameEntry) =
        PodRoute(SCREEN_GAME, mapOf(ARG_GAME to game.id.toString(), ARG_TITLE to game.displayTitle, ARG_CONSOLE to game.platformName))

    /** The id of the Pod. */
    companion object {
        /** Pod id, the one the Pod screens and the health records use. */
        const val ID = "builtin.saves"

        /** Name of the screen of one game's saves. */
        private const val SCREEN_GAME = "game"

        /** Route argument: the id of the game. */
        private const val ARG_GAME = "gameId"

        /** Route argument: the title of the game. */
        private const val ARG_TITLE = "title"

        /** Route argument: the name of its console. */
        private const val ARG_CONSOLE = "console"
    }
}
