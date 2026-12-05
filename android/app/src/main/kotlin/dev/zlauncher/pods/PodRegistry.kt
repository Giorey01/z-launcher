package dev.zlauncher.pods

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.vector.ImageVector
import dev.zlauncher.core.nativecore.GameEntry
import dev.zlauncher.core.nativecore.knownPodPermissions
import java.util.ServiceLoader
import kotlin.coroutines.cancellation.CancellationException

/** Characters an id may have (see [Pod.id]). */
private val ID_PATTERN = Regex("[a-z0-9._-]+")

/** Failures after which the providers are no longer read (a broken services file could fail on every step). */
private const val MAX_PROVIDER_FAILURES = 16

/** Maximum slot declarations evaluated per Pod (§7). */
const val MAX_SLOTS_PER_POD: Int = 16

/** Maximum lead tiles shown on a platform grid (§7). */
const val MAX_LEAD_TILES: Int = 3

/** Maximum tabs the Pods add to a game's sheet (§7, `zl-config` `MAX_GAME_TABS`). */
const val MAX_GAME_TABS: Int = 4

/** Maximum badges the Pods put on a game's sheet (§7, `zl-config` `MAX_GAME_BADGES`). */
const val MAX_GAME_BADGES: Int = 4

/** Longest text of a game badge, in characters (§7, `zl-config` `MAX_BADGE_CHARS`). */
const val MAX_BADGE_CHARS: Int = 12

/** Longest text of a Pod's notice (§8, `zl-config` `MAX_TOAST_CHARS`). */
const val MAX_TOAST_CHARS: Int = 120

/** Why a Pod was left out. */
enum class PodProblem {
    /** Its id is empty or has other characters than the allowed ones. */
    BAD_ID,

    /** Another Pod already has its id; the first one stays. */
    DUPLICATE_ID,

    /** Its provider failed to load or to list its Pods. */
    PROVIDER_FAILED,
}

/** A resolved Start menu item from a Pod slot. */
data class StartMenuSlotItem(
    /** Originating Pod id. */
    val podId: String,
    /** Item label. */
    val label: String,
    /** Icon displayed in the Start menu. */
    val icon: ImageVector,
    /** Target navigation route. */
    val route: PodRoute,
)

/** A resolved lead tile item for a platform grid slot. */
data class LeadTileSlotItem(
    /** Originating Pod id. */
    val podId: String,
    /** Label on the lead tile. */
    val label: String,
    /** Icon on the lead tile. */
    val icon: ImageVector,
    /** Target navigation route for the platform. */
    val route: PodRoute,
)

/** A resolved tab of a game's sheet (RF-78). */
data class GameTabItem(
    /** Originating Pod id. */
    val podId: String,
    /** Title on the tab. */
    val label: String,
    /** The Pod's content for the game. */
    val content: @Composable (host: PodHost, game: GameEntry) -> Unit,
)

/** A resolved badge of a game's sheet (RF-79): the text is already cut to size. */
data class GameBadgeItem(
    /** Originating Pod id. */
    val podId: String,
    /** The short text. */
    val text: String,
)

/** The Pods of this build, their resolved slots, and what was left out. */
class PodRegistry(
    /** The usable Pods with their metadata. */
    val entries: List<PodWithMetadata>,
    /** What was left out, with the id or provider class it was about. */
    val problems: List<Pair<PodProblem, String>>,
    /** Optional callback when a Pod entry point throws a failure (§10). */
    var onCrash: ((podId: String, reason: String) -> Unit)? = null,
    /** How a Pod's slots are asked for: the app passes its context so labels can come from resources. */
    private val slotsOf: (Pod) -> List<PodSlot> = { it.slots() },
) {
    /** The usable Pods, in registration order. */
    val pods: List<Pod> get() = entries.map { it.pod }

    /** The Pod with [id], if there is one. */
    fun find(id: String): Pod? = entries.firstOrNull { it.pod.id == id }?.pod

    /** The metadata for Pod with [id], if there is one. */
    fun findEntry(id: String): PodWithMetadata? = entries.firstOrNull { it.pod.id == id }

    /** Returns the evaluated and filtered slots declared by [entry] (§7, §10). */
    fun validSlots(entry: PodWithMetadata): List<PodSlot> {
        val result = runCatching { slotsOf(entry.pod) }
        if (result.isFailure) {
            onCrash?.invoke(entry.pod.id, "Exception in slots(): ${result.exceptionOrNull()?.message}")
            return emptyList()
        }
        val rawSlots = result.getOrDefault(emptyList()).take(MAX_SLOTS_PER_POD)
        return if (!entry.isExternal) {
            rawSlots
        } else {
            rawSlots.filter { it.manifestSlotName in entry.declaredSlots }
        }
    }

    /** Resolves all entries for the Start menu slot, synthesizing a fallback entry for slotless pods. */
    fun startMenuSlots(context: Context): List<StartMenuSlotItem> {
        val out = mutableListOf<StartMenuSlotItem>()
        for (entry in entries) {
            val slots = validSlots(entry)
            val menuSlots = slots.filterIsInstance<PodSlot.StartMenu>()
            if (menuSlots.isNotEmpty()) {
                for (slot in menuSlots) {
                    out += StartMenuSlotItem(entry.pod.id, slot.label, slot.icon, slot.route)
                }
            } else if (slots.isEmpty()) {
                // v1 backwards-compatibility: pods with no declared slots appear in the Start menu
                out += StartMenuSlotItem(entry.pod.id, entry.pod.title(context), entry.pod.icon, PodRoute("main"))
            }
        }
        return out
    }

    /** Resolves up to [MAX_LEAD_TILES] (3) platform grid lead tiles for [platformId] (§7). */
    fun platformGridLeadSlots(platformId: String): List<LeadTileSlotItem> = folderGridLeadSlots(listOf(platformId))

    /**
     * The lead tiles of a Home folder made of [platformIds] (one platform, or the members of a group folder such as PC):
     * each slot of a Pod gives one tile, for the first member it accepts, so a group folder shows the tiles of its
     * platforms without doubles; at most [MAX_LEAD_TILES] (3) (§7).
     */
    fun folderGridLeadSlots(platformIds: List<String>): List<LeadTileSlotItem> =
        entries.flatMap { matchingLeadSlots(it, platformIds) }.take(MAX_LEAD_TILES)

    private fun matchingLeadSlots(entry: PodWithMetadata, platformIds: List<String>): List<LeadTileSlotItem> =
        validSlots(entry).filterIsInstance<PodSlot.PlatformGridLead>().mapNotNull { slot ->
            val accepted = slot.platforms
            val platform = platformIds.firstOrNull { accepted == null || it in accepted } ?: return@mapNotNull null
            LeadTileSlotItem(entry.pod.id, slot.label, slot.icon, slot.routeForPlatform(platform))
        }

    /** The actions the Pods add to the menu of [game] (§7): those whose condition holds; a condition that fails is left out. */
    fun gameActionSlots(game: GameEntry): List<LeadTileSlotItem> = entries.flatMap { entry ->
        validSlots(entry).filterIsInstance<PodSlot.GameActions>()
            .filter { runCatching { it.condition(game) }.getOrDefault(false) }
            .mapNotNull { slot -> runCatching { LeadTileSlotItem(entry.pod.id, slot.label, slot.icon, slot.routeForGame(game)) }.getOrNull() }
    }

    /**
     * The tabs the Pods add to the sheet of [game] (§7), at most [MAX_GAME_TABS]: those whose condition holds; a
     * condition that fails counts as a crash of the Pod and leaves the tab out.
     */
    fun gameTabSlots(game: GameEntry): List<GameTabItem> = entries.flatMap { entry ->
        validSlots(entry).filterIsInstance<PodSlot.GameTab>()
            .filter { slot -> guarded(entry, "game tab condition") { slot.condition(game) } == true }
            .map { slot -> GameTabItem(entry.pod.id, slot.label, slot.content) }
    }.take(MAX_GAME_TABS)

    /**
     * The badges the Pods put on the sheet of [game] (§7), at most [MAX_GAME_BADGES]: the text of each, cut at
     * [MAX_BADGE_CHARS]; a blank one, or one whose Pod failed (counted as a crash), is left out.
     */
    suspend fun gameBadges(game: GameEntry): List<GameBadgeItem> {
        val out = mutableListOf<GameBadgeItem>()
        for (entry in entries) {
            for (slot in validSlots(entry).filterIsInstance<PodSlot.GameBadge>()) {
                val result = runCatching { slot.text(game) }
                val failure = result.exceptionOrNull()
                if (failure is CancellationException) throw failure
                failure?.let { onCrash?.invoke(entry.pod.id, "Exception in game badge: " + it.message) }
                result.getOrNull()?.trim()?.takeIf { it.isNotEmpty() }?.take(MAX_BADGE_CHARS)?.let { out += GameBadgeItem(entry.pod.id, it) }
            }
        }
        return out.take(MAX_GAME_BADGES)
    }

    /** Runs [block] for [entry]; an exception is reported as a crash of its Pod and gives `null`. */
    private fun <T> guarded(entry: PodWithMetadata, what: String, block: () -> T): T? =
        runCatching(block).onFailure { onCrash?.invoke(entry.pod.id, "Exception in " + what + ": " + it.message) }.getOrNull()

    /** The sections the Pods add to the launcher's settings (§7), with their Pod. */
    fun settingsSectionSlots(): List<Pair<String, PodSlot.SettingsSection>> = entries.flatMap { entry ->
        validSlots(entry).filterIsInstance<PodSlot.SettingsSection>().map { entry.pod.id to it }
    }

    /** Builds registries from services files, external pods, or a raw list. */
    companion object {
        /** The Pods the providers listed in `META-INF/services` give plus external pods. */
        fun load(
            loader: ClassLoader,
            externalPods: List<PodWithMetadata> = emptyList(),
            onCrash: ((podId: String, reason: String) -> Unit)? = null,
            slotsOf: (Pod) -> List<PodSlot> = { it.slots() },
        ): PodRegistry {
            val problems = mutableListOf<Pair<PodProblem, String>>()
            val builtinPods = providers(loader, problems).flatMap { provider ->
                runCatching { provider.pods() }
                    .onFailure { problems += PodProblem.PROVIDER_FAILED to provider.javaClass.name }
                    .getOrDefault(emptyList())
            }
            // A built-in Pod is part of the launcher and has no manifest: it holds every permission of the contract.
            val granted = knownPodPermissions().toSet()
            val builtinEntries = builtinPods.map { PodWithMetadata(it, emptySet(), granted, isExternal = false) }
            return from(builtinEntries + externalPods, problems, onCrash, slotsOf)
        }

        /** The providers [loader] finds; one that fails to load is noted in [problems] and skipped. */
        private fun providers(loader: ClassLoader, problems: MutableList<Pair<PodProblem, String>>): List<PodProvider> {
            val iterator = ServiceLoader.load(PodProvider::class.java, loader).iterator()
            val out = mutableListOf<PodProvider>()
            var more = true
            while (more && problems.size < MAX_PROVIDER_FAILURES) {
                val step = runCatching { if (iterator.hasNext()) iterator.next() else null }
                step.onFailure { problems += PodProblem.PROVIDER_FAILED to it.toString() }
                val provider = step.getOrNull()
                if (step.isSuccess && provider == null) more = false
                provider?.let(out::add)
            }
            return out
        }

        /** Checks [candidates]: bad ids and repeated ones are left out, the first of a repeated id stays. */
        fun from(
            candidates: List<PodWithMetadata>,
            earlier: List<Pair<PodProblem, String>> = emptyList(),
            onCrash: ((podId: String, reason: String) -> Unit)? = null,
            slotsOf: (Pod) -> List<PodSlot> = { it.slots() },
        ): PodRegistry {
            val problems = earlier.toMutableList()
            val seen = HashSet<String>()
            val entries = candidates.filter { entry ->
                when {
                    !ID_PATTERN.matches(entry.pod.id) -> false.also { problems += PodProblem.BAD_ID to entry.pod.id }
                    !seen.add(entry.pod.id) -> false.also { problems += PodProblem.DUPLICATE_ID to entry.pod.id }
                    else -> true
                }
            }
            return PodRegistry(entries, problems, onCrash, slotsOf)
        }
    }
}
