package dev.zlauncher.pods.builtin

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.EmojiEvents
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.R
import dev.zlauncher.core.CoreProvider
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.raPlatforms
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodHost
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.pods.PodSlot

/** The platforms that have a RetroAchievements console, read once from the core. */
private val consolePlatforms: Set<String> by lazy { runCatching { raPlatforms().toSet() }.getOrDefault(emptySet()) }

/** Route of the screen of the RetroAchievements account. */
internal const val ROUTE_ACCOUNT = "account"

/** Route of the screen that matches a game with RetroAchievements by hand. */
internal const val ROUTE_MATCH = "match"

/**
 * The built-in Achievements Pod (RF-32, RF-53 to RF-56, RF-79): a tab on the game's sheet with the achievements of the
 * game (RetroAchievements through its hash, Steam through its app id), a badge with the count ("12/40"), the screens
 * of the RetroAchievements account and of the match by hand, and, after a session, a notice for what was won
 * ([AchievementsWatcher]). It uses the same slots as a Pod from outside; the core it reads comes from [BuiltinServices].
 */
class AchievementsPod : Pod {
    override val id: String = POD_ID
    override val icon: ImageVector = Icons.Rounded.EmojiEvents

    override fun title(context: Context): String = context.getString(R.string.pod_ach_title)

    override fun slots(context: Context): List<PodSlot> =
        slotsWith { game -> badgeOf(context.builtinServices().core, game) }

    /** The slots of the Pod; [badge] gives the text of the badge of a game (the app reads it from the core). */
    internal fun slotsWith(badge: suspend (GameEntry) -> String?): List<PodSlot> = listOf(
        PodSlot.GameTab(
            label = "Achievements",
            condition = { hasAchievements(it.platformId, consolePlatforms) },
            content = { host, game -> AchievementsTab(host, game) },
        ),
        PodSlot.GameBadge(badge),
        PodSlot.SettingsSection("RetroAchievements", PodRoute(ROUTE_ACCOUNT)),
    )

    @Composable
    override fun Content(host: PodHost, route: PodRoute) {
        when (route.screen) {
            ROUTE_MATCH -> MatchScreen(host, route)
            else -> RaAccountScreen(host)
        }
    }

    /** What the Pod is called in the registry. */
    companion object {
        /** The id of the Pod. */
        const val POD_ID = "builtin.achievements"

        /** The count for the badge of [game] from the last reading ("12/40"); no network. */
        private suspend fun badgeOf(core: CoreProvider, game: GameEntry): String? =
            if (hasAchievements(game.platformId, consolePlatforms)) core.call { it.achievementsBadge(game.id) } else null
    }
}
