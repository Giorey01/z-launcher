package dev.zlauncher.overlay.trigger

/**
 * Tells when the keys of [combo] have been held together for [holdMs] (RF-88). Pure: the key events and the time come
 * in, [onKey] and [poll] say when the shortcut fires, once per hold; letting go of any key starts over.
 */
class ComboDetector(private val combo: Set<Int>, private val holdMs: Long) {
    /** The keys of the combination held now. */
    private val held = HashSet<Int>()

    /** When both keys were down, or `null`. */
    private var bothSince: Long? = null

    /** Whether the shortcut already fired for this hold. */
    private var fired = false

    /** A key went down or up at [now] (ms); `true` when this completes the hold. */
    fun onKey(keyCode: Int, down: Boolean, now: Long): Boolean {
        if (combo.isEmpty() || keyCode !in combo) return false
        if (down) held.add(keyCode) else held.remove(keyCode)
        if (held.size < combo.size) {
            bothSince = null
            fired = false
        } else if (bothSince == null) {
            bothSince = now
        }
        return poll(now)
    }

    /** Time passed to [now] (ms) with no key event: `true` when the keys held complete the hold now. */
    fun poll(now: Long): Boolean {
        val since = bothSince
        val due = since != null && !fired && now - since >= holdMs
        if (due) fired = true
        return due
    }
}
