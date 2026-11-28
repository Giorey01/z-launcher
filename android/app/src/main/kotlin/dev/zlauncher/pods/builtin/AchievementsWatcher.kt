package dev.zlauncher.pods.builtin

import android.content.Context
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.SoundAction
import dev.zlauncher.core.nativecore.achievementsNewsMaxTitles
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.pods.AppPodHost
import dev.zlauncher.ui.theme.ZTheme
import java.util.Locale

/**
 * The notice after a session (RF-55): when the launcher comes back from a game, the core reads the achievements of that
 * game again and tells what was won since the previous reading; the notice goes out through the Pod host with the theme's
 * notification sound (RF-80). It runs for every game that has an account to read with; a game never read before only gets
 * its first reading, so nothing old is announced as new.
 */
object AchievementsWatcher {
    /** Checks [gameId] after a session and shows the notice when something was won. */
    suspend fun afterSession(app: AppViewModel, gameId: Long) {
        val theme = app.theme.value ?: return
        val language = steamLanguage(Locale.getDefault().language)
        val news = runCatching { app.zl.core.call { it.achievementsAfterSession(gameId, language) } }.getOrNull().orEmpty()
        val context: Context = app.zl
        val text = unlockToast(
            news,
            achievementsNewsMaxTitles().toInt(),
            { title, points -> context.getString(R.string.ach_toast_one, title, points) },
            { count, titles -> context.getString(R.string.ach_toast_many, count, titles) },
        ) ?: return
        AchievementsState.changed()
        host(app, theme).toast(text, SoundAction.NOTIFICATION)
    }

    /** Reads the achievements of [gameId] (the cache answers when it is fresh) so the session has a reading to compare with. */
    suspend fun beforeSession(app: AppViewModel, gameId: Long) {
        val language = steamLanguage(Locale.getDefault().language)
        runCatching { app.zl.core.call { it.achievements(gameId, language, false) } }
    }

    /** A host for the Pod over the app, to show the notice with. */
    private fun host(app: AppViewModel, theme: ZTheme) =
        AppPodHost(AchievementsPod.POD_ID, emptySet(), app, theme)
}
