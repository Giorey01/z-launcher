package dev.zlauncher

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Star
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.GameKind
import dev.zlauncher.overlay.SurfaceInputs
import dev.zlauncher.overlay.SurfaceKind
import dev.zlauncher.overlay.chooseSurface
import dev.zlauncher.pods.MAX_OVERLAYS
import dev.zlauncher.pods.OverlaySession
import dev.zlauncher.pods.Pod
import dev.zlauncher.pods.PodRegistry
import dev.zlauncher.pods.PodSlot
import dev.zlauncher.pods.PodWithMetadata
import dev.zlauncher.pods.builtin.BuiltinPodProvider
import dev.zlauncher.pods.builtin.sessionSeconds
import dev.zlauncher.pods.overlaySlots
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The choice of the surface, the overlays the Pods declare and the time of the Log overlay (`docs/spec/overlay.md`). */
class OverlayHostTest {
    /** A dual-screen handheld, overlays on, one overlay, permission given: the inputs a test changes one by one. */
    private val base = SurfaceInputs(enabled = true, activeOverlays = 1, dualScreen = true, usesBothScreens = false, canDrawOver = true)

    @Test
    fun twoScreensWithOneFreeUseTheSecondScreen() {
        assertEquals(SurfaceKind.SECOND_SCREEN, chooseSurface(base))
        assertEquals(SurfaceKind.SECOND_SCREEN, chooseSurface(base.copy(canDrawOver = false)))
    }

    @Test
    fun aGameOnBothScreensFallsBackToTheBubble() {
        assertEquals(SurfaceKind.FLOATING, chooseSurface(base.copy(usesBothScreens = true)))
        assertEquals(SurfaceKind.NONE, chooseSurface(base.copy(usesBothScreens = true, canDrawOver = false)))
    }

    @Test
    fun aSingleScreenNeedsThePermissionForTheBubble() {
        val single = base.copy(dualScreen = false)
        assertEquals(SurfaceKind.FLOATING, chooseSurface(single))
        assertEquals(SurfaceKind.NONE, chooseSurface(single.copy(canDrawOver = false)))
    }

    @Test
    fun nothingIsDrawnWhenOffOrWithoutOverlays() {
        assertEquals(SurfaceKind.NONE, chooseSurface(base.copy(enabled = false)))
        assertEquals(SurfaceKind.NONE, chooseSurface(base.copy(activeOverlays = 0)))
    }

    /** A Pod with the given overlay ids, to fill a registry. */
    private class OverlayPod(override val id: String, private val overlays: List<String>) : Pod {
        override val icon get() = Icons.Rounded.Star
        override fun title(context: android.content.Context) = id
        override fun slots(): List<PodSlot> =
            overlays.map { PodSlot.Overlay(it, { _ -> it }, { _, _ -> }, { _, _ -> }) }
    }

    @Test
    fun overlaysGetAKeyAndBadOrRepeatedOnesAreLeftOut() {
        val pods = listOf(OverlayPod("a.pod", listOf("one", "Bad Id", "one")), OverlayPod("b.pod", listOf("two")))
        val registry = PodRegistry.from(pods.map { PodWithMetadata(it, emptySet(), emptySet(), isExternal = false) })
        assertEquals(listOf("a.pod:one", "b.pod:two"), registry.overlaySlots().map { it.key })
    }

    @Test
    fun theLimitCutsTheListOfOverlays() {
        val many = OverlayPod("many", (0 until MAX_OVERLAYS + 3).map { "o$it" })
        val registry = PodRegistry.from(listOf(PodWithMetadata(many, emptySet(), emptySet(), isExternal = false)))
        assertEquals(MAX_OVERLAYS, registry.overlaySlots().size)
    }

    @Test
    fun theLogPodOffersTheTodayOverlay() {
        val entries = BuiltinPodProvider().pods().map { PodWithMetadata(it, emptySet(), emptySet(), isExternal = false) }
        assertTrue(PodRegistry.from(entries).overlaySlots().any { it.key == "builtin.log:today" })
    }

    @Test
    fun theSessionTimeCountsFromTheStartAndNeverGoesNegative() {
        val game = GameEntry(1L, "t", "snes", "SNES", GameKind.ROM, false, "t", null, null, null, null, false)
        val session = OverlaySession(game, "org.emu", 0, startedAtMs = 10_000L)
        assertEquals(95L, sessionSeconds(session, 105_900L))
        assertEquals(0L, sessionSeconds(session, 5_000L))
    }
}
