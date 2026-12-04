package dev.zlauncher

import dev.zlauncher.pods.PodRegistry
import dev.zlauncher.pods.PodRoute
import dev.zlauncher.pods.PodSlot
import dev.zlauncher.pods.PodWithMetadata
import dev.zlauncher.pods.builtin.AchievementsPod
import dev.zlauncher.pods.builtin.BuiltinPodProvider
import dev.zlauncher.pods.builtin.LogPod
import dev.zlauncher.pods.builtin.ThemeHubPod
import dev.zlauncher.pods.builtin.saves.SavesAfterGame
import dev.zlauncher.pods.builtin.saves.SavesPod
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Tests for BuiltinPodProvider and its v2 Pod implementations (§7). */
class BuiltinPodProviderTest {

    @Test
    fun builtinPodProviderGivesThemeHubLogAchievementsSavesCapturesAndPerformancePods() {
        val provider = BuiltinPodProvider()
        val pods = provider.pods()
        assertEquals(6, pods.size)
        assertTrue(pods.any { it is dev.zlauncher.pods.builtin.perf.PerfPod })
        assertTrue(pods.any { it is ThemeHubPod })
        assertTrue(pods.any { it is LogPod })
        assertTrue(pods.any { it is AchievementsPod })
        assertTrue(pods.any { it is SavesPod })
        assertTrue(pods.any { it is dev.zlauncher.pods.builtin.captures.CapturesPod })
    }

    /** The default build registers the built-in Pods: without the services file in `main` the app has none. */
    @Test
    fun theDefaultBuildFindsTheBuiltinPodsThroughServiceLoader() {
        val found = PodRegistry.load(javaClass.classLoader!!).pods.map { it.id }
        assertTrue(found.containsAll(BuiltinPodProvider().pods().map { it.id }))
    }

    /** Without them the Log Pod throws on its first read of the library and takes the launcher down. */
    @Test
    fun builtinPodsHoldThePermissionsTheirServicesAsk() {
        val registry = PodRegistry.load(javaClass.classLoader!!)
        val log = registry.findEntry("builtin.log")!!
        assertTrue(log.permissions.containsAll(listOf("library.read", "launch")))
    }

    @Test
    fun themeHubPodDeclaresStartMenuAndSettingsSlots() {
        val themeHub = ThemeHubPod()
        assertEquals("builtin.themehub", themeHub.id)
        val slots = themeHub.slots()
        assertEquals(2, slots.size)
        assertTrue(slots.any { it is PodSlot.StartMenu && it.route == PodRoute("main") })
        assertTrue(slots.any { it is PodSlot.SettingsSection && it.route == PodRoute("main") })
    }

    @Test
    fun logPodDeclaresStartMenuAndOverlaySlots() {
        val logPod = LogPod()
        assertEquals("builtin.log", logPod.id)
        val slots = logPod.slots()
        assertEquals(2, slots.size)
        assertTrue(slots.any { it is PodSlot.StartMenu && it.route == PodRoute("main") })
        assertTrue(slots.any { it is PodSlot.Overlay && it.id == "today" })
    }

    @Test
    fun builtinPodsIntegrateIntoRegistryWithoutIssues() {
        val provider = BuiltinPodProvider()
        val entries = provider.pods().map { PodWithMetadata(it, emptySet(), emptySet(), isExternal = false) }
        val registry = PodRegistry.from(entries)
        assertEquals(6, registry.pods.size)
        assertNotNull(registry.find("builtin.perf"))
        assertNotNull(registry.find("builtin.themehub"))
        assertNotNull(registry.find("builtin.log"))
        assertNotNull(registry.find("builtin.achievements"))
        assertNotNull(registry.find("builtin.saves"))
        assertNotNull(registry.find("builtin.captures"))
        assertEquals(0, registry.problems.size)
    }

    /** The Saves Pod uses the contract of any Pod: a Start menu entry for the Vault and a tab in the game sheet. */
    @Test
    fun savesPodDeclaresTheVaultEntryAndTheGameTab() {
        val pod = SavesPod()
        assertEquals("builtin.saves", pod.id)
        val slots = pod.slotsLabeled("Saves")
        assertTrue(slots.any { it is PodSlot.StartMenu && it.route == PodRoute("main") })
        assertTrue(slots.any { it is PodSlot.GameTab })
        assertTrue("Y on a game must offer its saves", slots.any { it is PodSlot.GameActions })
        val registry = PodRegistry.from(listOf(PodWithMetadata(pod, emptySet(), emptySet(), isExternal = false)), slotsOf = { pod.slotsLabeled("Saves") })
        assertEquals(1, registry.validSlots(registry.entries.single()).filterIsInstance<PodSlot.GameTab>().size)
    }

    /** The notice after a game: copies first, then an emulator out of reach, else nothing (it must not erase another notice). */
    @Test
    fun theNoticeAfterAGameSaysOnlyWhatMatters() {
        val ref = dev.zlauncher.core.nativecore.ScopeRef("retroarch", "saves", 1L)
        fun outcome(status: String) = dev.zlauncher.core.nativecore.ScopeOutcome(ref, status, null, null)
        assertEquals(null, SavesAfterGame.noticeOf(listOf(outcome("UNCHANGED"), outcome("EMPTY")), emptyList()))
        assertEquals(dev.zlauncher.R.string.saves_auto_toast, SavesAfterGame.noticeOf(listOf(outcome("CREATED"), outcome("CREATED")), emptyList())?.res)
        assertEquals(listOf("2"), SavesAfterGame.noticeOf(listOf(outcome("CREATED"), outcome("CREATED")), emptyList())?.args)
        val blocked = SavesAfterGame.noticeOf(listOf(outcome("UNREACHABLE")), listOf("Dolphin"))
        assertEquals(dev.zlauncher.R.string.saves_auto_unreachable, blocked?.res)
        assertEquals(listOf("Dolphin"), blocked?.args)
    }

    /** The Performance Pod declares one overlay, which the settings know by the Pod's id and its own. */
    @Test
    fun perfPodDeclaresTheLiveOverlay() {
        val pod = dev.zlauncher.pods.builtin.perf.PerfPod()
        assertEquals("builtin.perf", pod.id)
        val overlay = pod.slots().filterIsInstance<PodSlot.Overlay>().single()
        assertEquals("live", overlay.id)
        assertEquals("builtin.perf:live", dev.zlauncher.pods.overlayKey(pod.id, overlay.id))
    }

    @Test
    fun achievementsPodDeclaresTheTabTheBadgeAndTheAccountRow() {
        val slots = AchievementsPod().slotsWith { null }
        assertTrue(slots.any { it is PodSlot.GameTab && it.label == "Achievements" })
        assertTrue(slots.any { it is PodSlot.GameBadge })
        assertTrue(slots.any { it is PodSlot.SettingsSection && it.route == PodRoute("account") })
    }
}
