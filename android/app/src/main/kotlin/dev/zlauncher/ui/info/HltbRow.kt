package dev.zlauncher.ui.info

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.HltbTimes
import java.text.NumberFormat
import java.util.Locale

/** Opacity of the white behind a time badge. */
private const val BADGE_ALPHA = 0.18f

/** Most digits after the decimal separator: the site's times are rounded to the half hour. */
private const val HOUR_DECIMALS = 1

/**
 * One time of the HowLongToBeat row.
 *
 * @property label String resource of its name.
 * @property hours The time in hours.
 */
data class HltbTime(val label: Int, val hours: Double)

/** The times the site has for a game, main story first; a time it lacks is left out. */
fun hltbTimesOf(times: HltbTimes): List<HltbTime> = listOfNotNull(
    times.mainHours?.let { HltbTime(R.string.info_hltb_main, it) },
    times.extraHours?.let { HltbTime(R.string.info_hltb_extra, it) },
    times.completeHours?.let { HltbTime(R.string.info_hltb_complete, it) },
)

/** Hours as [locale] writes them: "20" and "20.5" in English, "20,5" in Italian. */
fun formatHours(hours: Double, locale: Locale): String {
    val format = NumberFormat.getNumberInstance(locale)
    format.maximumFractionDigits = HOUR_DECIMALS
    format.minimumFractionDigits = 0
    return format.format(hours)
}

/** "Main story 20 h": the name of [item] and its hours in [locale], the one wording of the sheet and the hero. */
@Composable
fun hltbText(item: HltbTime, locale: Locale): String =
    stringResource(item.label) + " " + stringResource(R.string.info_hltb_hours, formatHours(item.hours, locale))

/** The HowLongToBeat times as small rounded badges ("Main story 20 h"); nothing when the game has none. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HltbRow(times: HltbTimes) {
    val items = hltbTimesOf(times)
    if (items.isEmpty()) return
    val locale = Locale.getDefault()
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (item in items) {
            Text(
                hltbText(item, locale),
                color = Color.White,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                modifier = Modifier.background(Color.White.copy(alpha = BADGE_ALPHA), RoundedCornerShape(50)).padding(horizontal = 10.dp, vertical = 3.dp),
            )
        }
    }
}
