package dev.zlauncher.pcgames

import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import dev.zlauncher.pods.LeadTileSlotItem
import dev.zlauncher.pods.PodRoute

/** The "pod id" of the lead tiles the launcher itself puts in a grid (no Pod is behind them). */
const val HOST_LEAD_ID = "@launcher"

/** Label key of the "Add game" tile of the PC folder; the grid compares it to know which action to run. */
private const val ADD_PC_GAME = "add_pc_game"

/**
 * The lead tiles the launcher puts at the start of the folder [platformId], before the ones Pods declare: the PC folder
 * gets "Add game" ([label] is its translated text), so the gamepad reaches it with the D-pad and A (RF-94).
 */
fun hostLeadTiles(platformId: String, label: String): List<LeadTileSlotItem> =
    if (platformId == PC_FOLDER) listOf(LeadTileSlotItem(HOST_LEAD_ID, label, Icons.Rounded.Add, PodRoute(ADD_PC_GAME))) else emptyList()

/** Whether [item] is the "Add game" tile of the PC folder. */
fun isAddPcGameTile(item: LeadTileSlotItem): Boolean = item.podId == HOST_LEAD_ID && item.route.screen == ADD_PC_GAME
