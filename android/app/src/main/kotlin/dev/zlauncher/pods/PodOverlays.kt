package dev.zlauncher.pods

/** Most overlays the launcher offers in total (`docs/spec/overlay.md`, `zl-config` `MAX_OVERLAYS`). */
const val MAX_OVERLAYS: Int = 8

/** Characters an overlay's own id may have, the same as a Pod's (see [Pod.id]). */
private val OVERLAY_ID_PATTERN = Regex("[a-z0-9._-]+")

/** An overlay a Pod declares (API 4), resolved: who owns it and the key the settings know it by. */
data class OverlayItem(
    /** The Pod's id and the overlay's id joined by a colon: unique among the Pods and free of commas. */
    val key: String,
    /** Id of the Pod that declares the overlay. */
    val podId: String,
    /** The declaration, with the label and the two views. */
    val slot: PodSlot.Overlay,
)

/** The key of the overlay [overlayId] of the Pod [podId]. */
fun overlayKey(podId: String, overlayId: String): String = "$podId:$overlayId"

/**
 * The overlays the Pods declare (API 4), in registration order and at most [MAX_OVERLAYS]. One whose id breaks the id
 * rules, or that repeats an id of the same Pod, is left out: the key is what the settings store.
 */
fun PodRegistry.overlaySlots(): List<OverlayItem> {
    val seen = HashSet<String>()
    return entries.flatMap { entry ->
        validSlots(entry).filterIsInstance<PodSlot.Overlay>()
            .filter { OVERLAY_ID_PATTERN.matches(it.id) }
            .map { OverlayItem(overlayKey(entry.pod.id, it.id), entry.pod.id, it) }
    }.filter { seen.add(it.key) }.take(MAX_OVERLAYS)
}
