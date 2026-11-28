package dev.zlauncher.audio

import android.media.AudioAttributes
import android.media.MediaPlayer
import android.util.Log

/** Log tag of the jingles. */
private const val TAG = "ZJingle"

/**
 * Plays the jingle of a game (RF-52): one short file at a time, at the jingle volume of the settings, played once. A
 * new jingle, or [stop], cuts the one still playing. The file comes from the core (`jingleForGame`).
 */
class JinglePlayer {
    /** The player of the jingle sounding now, `null` when none. */
    private var player: MediaPlayer? = null

    /** Plays the file at [path] once at [volume] (0 to 1); a file that cannot be played is logged and skipped. */
    @Synchronized
    fun play(path: String, volume: Float) {
        stop()
        val level = volume.coerceIn(0f, 1f)
        if (level == 0f) return
        player = runCatching { open(path, level) }.onFailure { Log.w(TAG, "cannot play $path", it) }.getOrNull()
    }

    /** Cuts the jingle that is playing, if any. */
    @Synchronized
    fun stop() {
        player?.release()
        player = null
    }

    /** A player on [path], started; it releases itself at the end. */
    private fun open(path: String, level: Float): MediaPlayer = MediaPlayer().apply {
        setAudioAttributes(
            AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_GAME).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
        )
        setDataSource(path)
        setVolume(level, level)
        setOnCompletionListener { done -> release(done) }
        prepare()
        start()
    }

    /** Frees the player that ended, unless a newer jingle has replaced it. */
    @Synchronized
    private fun release(done: MediaPlayer) {
        done.release()
        if (player === done) player = null
    }
}
