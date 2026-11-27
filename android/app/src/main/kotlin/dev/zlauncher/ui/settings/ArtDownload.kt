package dev.zlauncher.ui.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ImageScrapeReport
import dev.zlauncher.core.nativecore.MetaReport
import dev.zlauncher.core.nativecore.MetaSource
import dev.zlauncher.core.nativecore.SourceStatus
import dev.zlauncher.core.nativecore.ScrapeListener
import dev.zlauncher.core.nativecore.ScrapeStop
import dev.zlauncher.nav.UiMessage
import java.util.concurrent.atomic.AtomicBoolean

/**
 * The state of one metadata or art run: the source being asked, the games done so far and the cancel request. The core calls
 * [onGame] and [isCancelled] from its worker thread; Compose state may be written from there.
 */
class ArtDownload : ScrapeListener {
    /** Games finished so far, `null` before the first one. */
    var done by mutableStateOf<Pair<Int, Int>?>(null)
        private set

    /** The source being asked, `null` for a run of one source or before the first. */
    var source by mutableStateOf<MetaSource?>(null)
        private set

    /** Set when the user asked to stop. */
    private val cancel = AtomicBoolean(false)

    /** Asks the run to stop after the current game. */
    fun requestCancel() = cancel.set(true)

    /** Progress from the core. */
    override fun onGame(done: UInt, total: UInt) {
        this.done = done.toInt() to total.toInt()
    }

    /** The run moves on to [source]: its games count from zero. */
    override fun onSource(source: MetaSource) {
        this.source = source
        done = null
    }

    /** Whether the run should stop. */
    override fun isCancelled(): Boolean = cancel.get()
}

/** The message that sums up a finished download: how it ended, then the numbers. */
fun ImageScrapeReport.toMessage(): UiMessage = when (stopped) {
    ScrapeStop.MISSING_KEY -> UiMessage(R.string.msg_sgdb_need_key)
    ScrapeStop.KEY_REFUSED -> UiMessage(R.string.msg_sgdb_key_refused)
    ScrapeStop.OFFLINE, ScrapeStop.RATE_LIMITED -> UiMessage(R.string.msg_sgdb_offline)
    ScrapeStop.CANCELLED -> UiMessage(R.string.msg_sgdb_cancelled, listOf(images.toString()))
    null -> UiMessage(
        R.string.msg_sgdb_result,
        listOf(images.toString(), updated.toString(), notFound.toString()),
    )
}

/** The message that sums up a finished run of Steam store details: how it ended, then the numbers. */
fun ImageScrapeReport.toSteamDetailsMessage(): UiMessage = when (stopped) {
    ScrapeStop.OFFLINE, ScrapeStop.RATE_LIMITED -> UiMessage(R.string.msg_steam_store_offline, listOf(updated.toString()))
    ScrapeStop.CANCELLED -> UiMessage(R.string.msg_steam_details_cancelled, listOf(updated.toString()))
    ScrapeStop.MISSING_KEY, ScrapeStop.KEY_REFUSED, null -> UiMessage(
        R.string.msg_steam_details_result,
        listOf(updated.toString(), images.toString(), notFound.toString()),
    )
}

/** The message that sums up a finished metadata run: how it ended, then the fields filled and the games not found. */
fun MetaReport.toMessage(): UiMessage {
    val filled = sources.sumOf { it.filled.toLong() }.toString()
    val notFound = sources.sumOf { it.notFound.toLong() }.toString()
    val statuses = sources.map { it.status }
    return when {
        statuses.isEmpty() -> UiMessage(R.string.msg_meta_nothing)
        SourceStatus.CANCELLED in statuses -> UiMessage(R.string.msg_meta_cancelled, listOf(filled))
        SourceStatus.KEY_REFUSED in statuses -> UiMessage(R.string.msg_sgdb_key_refused)
        SourceStatus.QUOTA_REACHED in statuses -> UiMessage(R.string.msg_meta_quota, listOf(filled))
        SourceStatus.OFFLINE in statuses -> UiMessage(R.string.msg_meta_offline, listOf(filled))
        SourceStatus.RATE_LIMITED in statuses -> UiMessage(R.string.msg_meta_rate_limited, listOf(filled))
        SourceStatus.METERED in statuses ->
            UiMessage(R.string.msg_meta_metered, listOf(filled, statuses.count { it == SourceStatus.METERED }.toString()))
        else -> UiMessage(R.string.msg_meta_result, listOf(filled, notFound))
    }
}
