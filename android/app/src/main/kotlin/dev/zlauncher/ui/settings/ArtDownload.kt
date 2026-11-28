package dev.zlauncher.ui.settings

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.ImageScrapeReport
import dev.zlauncher.core.nativecore.MetaReport
import dev.zlauncher.core.nativecore.MetaSource
import dev.zlauncher.core.nativecore.SourceState
import dev.zlauncher.core.nativecore.SourceStatus
import dev.zlauncher.core.nativecore.ScrapeListener
import dev.zlauncher.core.nativecore.ScrapeStop
import dev.zlauncher.nav.UiMessage
import java.util.concurrent.atomic.AtomicBoolean

/** What one source of a metadata run is doing: its own games done and total, and its state. */
data class SourceRun(
    /** Games the source has gone through. */
    val done: Int,
    /** Games it has to go through. */
    val total: Int,
    /** Running, waiting for Wi-Fi, out of quota, done, failed... */
    val state: SourceState,
)

/**
 * The state of one metadata or art run: the progress of each source and of the whole, the games done so far of an art
 * download and the cancel request. The core calls these from its worker threads (a metadata run has one per source);
 * Compose state may be written from there.
 */
class ArtDownload : ScrapeListener {
    /** Games finished so far, `null` before the first one. */
    var done by mutableStateOf<Pair<Int, Int>?>(null)
        private set

    /** Each source of a metadata run with its own progress; empty for an art download. */
    val sources = mutableStateMapOf<MetaSource, SourceRun>()

    /** Games done and to do over all the sources of a metadata run, `null` outside one. */
    var overall by mutableStateOf<Pair<Int, Int>?>(null)
        private set

    /** Counts the events of a metadata run, so the rows are drawn again when one comes. */
    var revision by mutableIntStateOf(0)
        private set

    /** Set when the user asked to stop. */
    private val cancel = AtomicBoolean(false)

    /** Asks the run to stop after the current game. */
    fun requestCancel() = cancel.set(true)

    /** Progress from the core. */
    override fun onGame(done: UInt, total: UInt) {
        this.done = done.toInt() to total.toInt()
    }

    /** [source] is at [done] of [total] games and in [state]. */
    override fun onSourceProgress(source: MetaSource, done: UInt, total: UInt, state: SourceState) {
        sources[source] = SourceRun(done.toInt(), total.toInt(), state)
        revision++
    }

    /** The sum over the sources. */
    override fun onOverallProgress(done: UInt, total: UInt) {
        overall = done.toInt() to total.toInt()
        revision++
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
