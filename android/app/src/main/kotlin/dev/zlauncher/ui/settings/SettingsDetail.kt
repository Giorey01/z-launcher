package dev.zlauncher.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.nav.AppViewModel
import dev.zlauncher.ui.hero.StatusPill
import dev.zlauncher.ui.theme.LocalBackdrop
import dev.zlauncher.ui.theme.LocalZTheme
import dev.zlauncher.ui.theme.ZPanel

/** Side of the big badge of the detail panel. */
private val DETAIL_BADGE = 132.dp

/** Side of the small badge of the category, at the top left of the panel. */
private val CHIP_BADGE = 30.dp

/**
 * The grid display while the settings are open (dual-screen mode): a panel about what the cursor is on. On the rail
 * it shows the category; in a list, the focused row with its whole description (the list cuts it to one line) and
 * its current value. The category stays at the top left, the version at the bottom, the status pill at the top right.
 */
@Composable
fun SettingsAside(app: AppViewModel) {
    val theme = LocalZTheme.current
    val model = app.settings
    val rows = rememberRows(app, theme, LocalContext.current)
    val row = rows.getOrNull(model.row)?.takeUnless { model.inRail }
    CompositionLocalProvider(LocalBackdrop provides null) {
        Box(Modifier.fillMaxSize().background(theme.backgroundBrush())) {
            Box(
                Modifier.padding(start = 16.dp, end = 16.dp, top = 66.dp, bottom = 8.dp).fillMaxSize()
                    .background(theme.textPrimary.copy(alpha = 0.10f), RoundedCornerShape(20.dp)),
            ) {
                CategoryChip(model.category, Modifier.align(Alignment.TopStart).padding(18.dp))
                Column(
                    Modifier.align(Alignment.Center).padding(start = 40.dp, end = 40.dp, bottom = 24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(16.dp),
                ) {
                    CategoryBadge(model.category, row?.icon ?: model.category.icon(), DETAIL_BADGE)
                    DetailTexts(row?.title ?: model.category.title(), if (row != null) row.subtitle else model.category.subtitle())
                    row?.let { valueText(it.control) }?.let { ValuePill(it) }
                }
                VersionLine(app, Modifier.align(Alignment.BottomCenter).padding(bottom = 16.dp))
            }
            StatusPill(Modifier.align(Alignment.TopEnd).padding(top = 10.dp, end = 16.dp))
        }
    }
}

/** The app name and its version, small, at the bottom of the panel. */
@Composable
private fun VersionLine(app: AppViewModel, modifier: Modifier) {
    val version = app.zl.packageManager.getPackageInfo(app.zl.packageName, 0).versionName.orEmpty()
    Text(
        stringResource(R.string.app_name) + " · " + stringResource(R.string.st_about_version, version),
        modifier,
        color = LocalZTheme.current.textPrimary.copy(alpha = 0.45f),
        fontSize = 12.sp,
        fontWeight = FontWeight.Medium,
    )
}

/** The small badge and the name of the category, at the top left. */
@Composable
private fun CategoryChip(category: Category, modifier: Modifier) {
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        CategoryBadge(category, category.icon(), CHIP_BADGE)
        Text(
            category.title(),
            Modifier.padding(start = 10.dp),
            color = LocalZTheme.current.textPrimary.copy(alpha = 0.7f),
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

/** The title in the accent colour and the description under it, whole. */
@Composable
private fun DetailTexts(title: String, description: String?) {
    val theme = LocalZTheme.current
    Text(title, color = theme.accentStart, fontSize = 26.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
    description?.let {
        Text(it, color = theme.textPrimary.copy(alpha = 0.7f), fontSize = 16.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
    }
}

/** The current value of a row, as text: the chosen option, on or off, the slider's label or the shown value. */
@Composable
private fun valueText(control: Control): String? = when (control) {
    is Control.Dropdown -> control.options.getOrNull(control.selected)
    is Control.Switch -> stringResource(if (control.on) R.string.st_detail_on else R.string.st_detail_off)
    is Control.Slider -> control.label
    is Control.Value -> control.text
    else -> null
}

/** The current value in a small pill. */
@Composable
private fun ValuePill(text: String) {
    ZPanel(Modifier, RoundedCornerShape(16.dp), elevation = 4.dp) {
        Text(
            text,
            Modifier.padding(horizontal = 20.dp, vertical = 8.dp),
            color = LocalZTheme.current.textPrimary.copy(alpha = 0.9f),
            fontSize = 16.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}
