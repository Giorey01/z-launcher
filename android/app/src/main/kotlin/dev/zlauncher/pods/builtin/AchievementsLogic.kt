package dev.zlauncher.pods.builtin

import dev.zlauncher.core.nativecore.NewUnlock

/** Platform that holds the Steam games. A format fact (the folder of the `.steamappid` files). */
internal const val STEAM_PLATFORM = "steam"

/** Names of newly unlocked achievements a notice lists before the dots (`zl-config` `achievements::NEWS_MAX_TITLES`). */
const val NEWS_MAX_TITLES = 3

/** Share of 100 in a percentage. */
private const val PERCENT = 100

/** The Steam name of the language of the app: the texts of Steam achievements come in it. */
fun steamLanguage(language: String): String = if (language.lowercase().startsWith("it")) "italian" else "english"

/** Whole percent of [unlocked] over [total], 0 when there is nothing to unlock. */
fun percentOf(unlocked: Int, total: Int): Int = if (total <= 0) 0 else unlocked * PERCENT / total

/**
 * What a notice says about [news]: how many were won, and the titles of the first [maxTitles].
 * The words come from [one] (one achievement: title, points) and [many] (count, the titles joined).
 */
fun unlockToast(
    news: List<NewUnlock>,
    maxTitles: Int,
    one: (title: String, points: Int) -> String,
    many: (count: Int, titles: String) -> String,
): String? = when {
    news.isEmpty() -> null
    news.size == 1 -> one(news[0].title, news[0].points.toInt())
    else -> many(news.size, news.take(maxTitles).joinToString(", ") { it.title } + if (news.size > maxTitles) "…" else "")
}

/** Whether a platform can have achievements: it has a RetroAchievements console, or it is Steam. */
fun hasAchievements(platformId: String, raPlatforms: Set<String>): Boolean = platformId == STEAM_PLATFORM || platformId in raPlatforms
