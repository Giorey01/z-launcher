package dev.zlauncher.ui.settings

import android.content.Context
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Gamepad
import androidx.compose.material.icons.rounded.RestartAlt
import androidx.compose.material.icons.rounded.SwapHoriz
import androidx.lifecycle.viewModelScope
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.Core
import dev.zlauncher.core.nativecore.CoreException
import dev.zlauncher.core.nativecore.RemapButton
import dev.zlauncher.input.PadDevice
import dev.zlauncher.input.REMAP_KEYS
import dev.zlauncher.input.buttonOf
import dev.zlauncher.launch.toMessage
import dev.zlauncher.nav.AppViewModel
import kotlinx.coroutines.launch

/** The name of a button as the page shows it (the Xbox names, which Android's layout follows). */
internal fun buttonName(button: RemapButton): String = when (button) {
    RemapButton.L1 -> "LB"
    RemapButton.R1 -> "RB"
    RemapButton.L2 -> "LT"
    RemapButton.R2 -> "RT"
    RemapButton.START -> "Start"
    RemapButton.SELECT -> "Select"
    else -> button.name
}

/** The physical button that gives [role] under [table] (physical key code to the one the launcher sees). */
internal fun physicalFor(role: RemapButton, table: Map<Int, Int>): RemapButton {
    val wanted = REMAP_KEYS[role] ?: return role
    val physical = table.entries.firstOrNull { it.value == wanted }?.key
        ?: wanted.takeIf { it !in table.keys }
    return physical?.let(::buttonOf) ?: role
}

/**
 * The Remap buttons page (RF-38): the controller used last, then one row per role (A, B, ... as the launcher reads them)
 * with the physical button that gives it. A on a role waits for the button to use for it; the button that had the role
 * takes the old one of the pressed button, so no role is lost. The last row puts every button back.
 */
class RemapRows(private val app: AppViewModel, private val context: Context) {
    /** The text of the string [id] with [args]. */
    private fun s(id: Int, vararg args: Any): String = context.getString(id, *args)

    /** The rows of the page. */
    fun build(): List<SettingRow> {
        val device = app.remapper.lastDevice
            ?: return listOf(SettingRow("remap_none", Icons.Rounded.Gamepad, s(R.string.st_remap_no_device), s(R.string.st_remap_no_device_sub)))
        val table = app.remapper.tableOf(device.key)
        val name = device.name.ifBlank { device.key }
        val head = SettingRow("remap_device", Icons.Rounded.Gamepad, s(R.string.st_remap_device, name), s(R.string.st_remap_device_sub))
        val swaps = listOf(
            swapRow(RemapButton.A to RemapButton.B, device, table),
            swapRow(RemapButton.X to RemapButton.Y, device, table),
        )
        return listOf(head) + swaps + RemapButton.entries.map { roleRow(it, device, table) } + resetRow(device)
    }

    /** The row of one role: which button gives it, or the prompt while the page waits for one. */
    private fun roleRow(role: RemapButton, device: PadDevice, table: Map<Int, Int>): SettingRow {
        val waiting = app.remapper.captureFor == role
        val physical = physicalFor(role, table)
        val subtitle = if (waiting) s(R.string.st_remap_press, buttonName(role)) else s(R.string.st_remap_given_by, buttonName(physical))
        return SettingRow(
            "remap:" + role.name, Icons.Rounded.SwapHoriz, buttonName(role), subtitle, Control.Chevron,
            onActivate = { wait(role, device) },
        )
    }

    /**
     * A switch that swaps the two roles of [pair] on [device]: on while each is given by the other's button. Either
     * way the same assignment flips it, since giving the first role to the button of the second hands the second back.
     */
    private fun swapRow(pair: Pair<RemapButton, RemapButton>, device: PadDevice, table: Map<Int, Int>): SettingRow {
        val (first, second) = pair
        val title = if (first == RemapButton.A) R.string.st_swap_ab else R.string.st_swap_xy
        val on = physicalFor(first, table) == second && physicalFor(second, table) == first
        val sub = s(R.string.st_swap_sub, buttonName(first), buttonName(second))
        return SettingRow(
            "remap_swap_" + first.name, Icons.Rounded.SwapHoriz, s(title), sub,
            Control.Switch(on) { store(device.key) { it.assignButton(device.key, physicalFor(second, table), first) } },
        )
    }

    /** Waits for the button to use for [role], then stores it and reads the table again. */
    private fun wait(role: RemapButton, device: PadDevice) {
        app.remapper.capture(role) { physical, from ->
            val key = if (from.key == "name:") device.key else from.key
            store(key) { it.assignButton(key, physical, role) }
        }
    }

    /** The row that puts every button of [device] back. */
    private fun resetRow(device: PadDevice) = SettingRow(
        "remap_reset", Icons.Rounded.RestartAlt, s(R.string.st_remap_reset), s(R.string.st_remap_reset_sub), Control.Chevron,
        onActivate = { store(device.key) { it.resetControllerRemap(device.key) } },
    )

    /** Runs a change of the remapping of [key] on the core, then reads its table again. */
    private fun store(key: String, change: (Core) -> Unit) {
        app.viewModelScope.launch {
            try {
                app.zl.core.call(change)
            } catch (e: CoreException) {
                app.message = e.toMessage()
            }
            app.remapper.reload(key)
        }
    }
}
