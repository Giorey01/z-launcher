package dev.zlauncher.ui.social

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.SteamFriend
import dev.zlauncher.core.nativecore.SteamFriends
import dev.zlauncher.core.nativecore.SteamPresence
import dev.zlauncher.core.nativecore.SteamProblem
import dev.zlauncher.launch.toMessage
import dev.zlauncher.ui.text
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.common.HeaderTitle
import dev.zlauncher.ui.pad.FocusRestorer
import dev.zlauncher.ui.pad.PadTile
import dev.zlauncher.ui.settings.steamProblemMessage
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** Share of the screen width the panel takes. */
private const val PANEL_WIDTH = 0.4f

/** Opacity of the scrim over the rest of the screen. */
private const val SCRIM_ALPHA = 0.35f

/** Side of a friend's avatar. */
private val AVATAR = 40.dp

/** Side of the presence dot. */
private val DOT = 10.dp

/** Focus key of the friend with [steamId]. */
internal fun friendKey(steamId: ULong): String = "social:" + steamId

/** What the panel shows: still loading, or the answer of the core. */
private sealed interface SocialState {
    /** The friends are being read. */
    data object Loading : SocialState

    /** The answer. */
    data class Ready(
        /** The friends, or why there are none. */
        val friends: SteamFriends,
    ) : SocialState
}

/** Dot of a friend who is playing. */
private val PLAYING = Color(0xFF8BC34A)

/** Dot of a friend who is offline. */
private val OFFLINE = Color(0xFF8A8A8A)

/** Dot of a friend who is busy or away. */
private val AWAY = Color(0xFFFFB300)

/** Dot of a friend who is online. */
private val ONLINE = Color(0xFF4FC3F7)

/** The colour of the dot of [presence]: green playing, blue online, amber busy or away, grey offline. */
internal fun presenceColor(presence: SteamPresence, playing: Boolean): Color = when {
    playing -> PLAYING
    presence == SteamPresence.OFFLINE -> OFFLINE
    presence == SteamPresence.BUSY || presence == SteamPresence.AWAY || presence == SteamPresence.SNOOZE -> AWAY
    else -> ONLINE
}

/**
 * The social panel (LB, RF-69): a sheet at the left with the Steam friends of the account set in the settings, read
 * only, the players first. Without a key, with a private list or offline it says why. LB again, B or a tap outside
 * closes it.
 */
@Composable
fun SocialPanel(app: AppViewModel) {
    val state by produceState<SocialState>(SocialState.Loading, app.resumeTick) {
        value = try {
            SocialState.Ready(app.zl.core.call { it.steamFriends() })
        } catch (e: CoreException) {
            app.message = e.toMessage()
            SocialState.Ready(SteamFriends(emptyList(), SteamProblem.OFFLINE))
        }
    }
    val memory = app.memory("social")
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = SCRIM_ALPHA)).clickable { app.overlay = null }) {
        ZPanel(
            Modifier.fillMaxWidth(PANEL_WIDTH).fillMaxHeight().systemBarsPadding().padding(10.dp).clickable(enabled = false) {},
            RoundedCornerShape(22.dp),
        ) {
            Column(Modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                HeaderTitle(stringResource(R.string.social_title))
                when (val s = state) {
                    SocialState.Loading -> Note(stringResource(R.string.social_loading))
                    is SocialState.Ready -> FriendsBody(s.friends, memory)
                }
            }
        }
    }
    val first = (state as? SocialState.Ready)?.friends?.friends?.firstOrNull()?.let { friendKey(it.steamId) }
    FocusRestorer(memory, app.resumeTick, first != null, first)
}

/** The list, or the reason it is empty. */
@Composable
private fun FriendsBody(friends: SteamFriends, memory: dev.zlauncher.ui.pad.FocusMemory) {
    friends.problem?.let {
        Note(if (it == SteamProblem.PRIVATE_PROFILE) stringResource(R.string.social_private) else steamProblemMessage(it).text())
        return
    }
    if (friends.friends.isEmpty()) {
        Note(stringResource(R.string.social_no_friends))
        return
    }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        items(friends.friends, key = { it.steamId.toString() }) { friend ->
            PadTile({}, Modifier.fillMaxWidth().then(memory.track(friendKey(friend.steamId)))) { FriendRow(friend) }
        }
    }
}

/** A line of explanation in the panel. */
@Composable
private fun Note(text: String) {
    Text(text, color = LocalZTheme.current.textSecondary, fontSize = 15.sp)
}

/** One friend: avatar with the presence dot, name, and the game or the state. */
@Composable
private fun FriendRow(friend: SteamFriend) {
    val theme = LocalZTheme.current
    Row(Modifier.padding(10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.size(AVATAR)) {
            Box(Modifier.size(AVATAR).clip(CircleShape).background(theme.cardBrush()))
            friend.avatar?.let { AsyncImage(it, null, Modifier.size(AVATAR).clip(CircleShape), contentScale = ContentScale.Crop) }
            Box(
                Modifier.align(Alignment.BottomEnd).size(DOT).clip(CircleShape)
                    .background(presenceColor(friend.presence, friend.game != null)),
            )
        }
        Column {
            Text(friend.name, color = theme.textPrimary, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(statusLine(friend), color = theme.textSecondary, fontSize = 13.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** "Playing Hades", or the translated state. */
@Composable
private fun statusLine(friend: SteamFriend): String {
    friend.game?.let { return stringResource(R.string.social_playing, it) }
    return stringResource(
        when (friend.presence) {
            SteamPresence.OFFLINE -> R.string.social_offline
            SteamPresence.ONLINE -> R.string.social_online
            SteamPresence.BUSY -> R.string.social_busy
            SteamPresence.AWAY, SteamPresence.SNOOZE -> R.string.social_away
            SteamPresence.LOOKING_TO_TRADE -> R.string.social_trade
            SteamPresence.LOOKING_TO_PLAY -> R.string.social_looking
        },
    )
}
