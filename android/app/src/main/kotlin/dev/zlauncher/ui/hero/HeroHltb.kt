package dev.zlauncher.ui.hero

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.ZLauncherApp
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.HltbTimes
import dev.zlauncher.ui.info.hltbText
import dev.zlauncher.ui.info.hltbTimesOf
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel
import java.util.Locale

/** Games whose HowLongToBeat times the hero remembers, so moving back to one shows them at once. */
private const val CACHE_SIZE = 64

/**
 * The last HowLongToBeat times read per game id (least recently used out first). A game with no data is
 * remembered as `null` so it does not flash a stale value either; [contains] tells the two apart.
 */
class HltbCache(private val capacity: Int = CACHE_SIZE) {
    private val map = object : LinkedHashMap<Long, HltbTimes?>(capacity, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Long, HltbTimes?>) = size > capacity
    }

    /** The remembered times of [gameId], `null` when unknown or when the game has none. */
    @Synchronized
    operator fun get(gameId: Long): HltbTimes? = map[gameId]

    /** Whether [gameId] has been read before, with or without data. */
    @Synchronized
    operator fun contains(gameId: Long): Boolean = map.containsKey(gameId)

    /** Remembers [times] for [gameId]. */
    @Synchronized
    operator fun set(gameId: Long, times: HltbTimes?) {
        map[gameId] = times
    }
}

/** The cache of the hero, shared by the games that come and go under the focus. */
private val heroHltbCache = HltbCache()

/**
 * The times of [gameId]: what was remembered at once (never another game's), then the fresh read off the main
 * thread. The read of a game left behind is cancelled when the focus moves on.
 */
@Composable
private fun rememberHeroHltb(gameId: Long): HltbTimes? {
    val core = (LocalContext.current.applicationContext as ZLauncherApp).core
    return produceState(heroHltbCache[gameId], gameId) {
        val fresh = try {
            core.call { it.gameHltb(gameId) }
        } catch (_: CoreException) {
            return@produceState
        }
        heroHltbCache[gameId] = fresh
        value = fresh
    }.value
}

/**
 * The HowLongToBeat times of a game as one themed badge group ("Main story 20 h · Completionist 40 h") for the
 * hero. Nothing is drawn when the setting is off or the game has no times.
 */
@Composable
fun HeroHltb(gameId: Long, modifier: Modifier = Modifier) {
    val theme = LocalZTheme.current
    if (!theme.settings.heroShowHltb) return
    val items = rememberHeroHltb(gameId)?.let { hltbTimesOf(it) }.orEmpty()
    if (items.isEmpty()) return
    val locale = Locale.getDefault()
    ZPanel(modifier, RoundedCornerShape(24.dp), elevation = 4.dp) {
        Row(
            Modifier.padding(horizontal = 18.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(18.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            for (item in items) {
                Text(hltbText(item, locale), color = theme.textPrimary, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            }
        }
    }
}
