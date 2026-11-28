package dev.zlauncher.ui.status

import android.content.Context
import android.content.Intent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.hero.rememberDeviceStatus
import dev.zlauncher.ui.pad.requestSoon
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** Share of the screen width the status panel takes. */
private const val PANEL_WIDTH = 0.5f

/** Space between the rows. */
private val ROW_GAP = 8.dp

/** What the panel needs from its surroundings to carry out a control: the context, the state and a way to ask a permission. */
internal class PanelActions(
    /** The context that starts the system screens. */
    val context: Context,
    /** The state shown, read again after each change. */
    val state: StatusState,
    /** Asks the user for a runtime permission. */
    val askPermission: (String) -> Unit,
) {
    /** Opens a system screen; a device that has none of it does nothing. */
    fun open(intent: Intent) {
        try {
            context.startActivity(intent)
        } catch (_: android.content.ActivityNotFoundException) {
            // The device has no such screen: nothing to open.
        }
    }
}

/**
 * The status panel (RF-68): a side sheet along the right edge with the Wi-Fi, Bluetooth, Do Not Disturb, brightness
 * and volume controls, the battery and the notifications. Opened with RB from the Home; B closes it. A permission is
 * asked only when the user uses the control that needs it, and the row says why before.
 */
@Composable
fun StatusPanel(app: AppViewModel) {
    val context = LocalContext.current
    val state = rememberStatusState()
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { state.refresh() }
    val actions = PanelActions(context, state, launcher::launch)
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { first.requestSoon() }
    Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.35f))) {
        ZPanel(
            Modifier.fillMaxWidth(PANEL_WIDTH).fillMaxHeight().align(Alignment.TopEnd).windowInsetsPadding(WindowInsets.safeDrawing),
            RoundedCornerShape(topStart = 28.dp, bottomStart = 28.dp),
        ) {
            Column(Modifier.verticalScroll(rememberScrollState()).padding(16.dp), Arrangement.spacedBy(ROW_GAP)) {
                PanelHeader()
                ConnectivitySection(actions, Modifier.focusRequester(first))
                SettingsSection(app, actions)
                NotificationsSection(app, actions)
            }
        }
    }
}

/** The title, the battery and the key hints. */
@Composable
private fun PanelHeader() {
    val theme = LocalZTheme.current
    val battery = rememberDeviceStatus()
    Text(stringResource(R.string.status_title), color = theme.textPrimary, fontSize = 22.sp)
    if (battery.battery >= 0) {
        val id = if (battery.charging) R.string.status_battery_charging else R.string.status_battery
        Text(stringResource(id, battery.battery), color = theme.textSecondary, fontSize = 14.sp)
    }
    Text(stringResource(R.string.status_hint), color = theme.textSecondary, fontSize = 12.sp)
}
