package dev.zlauncher.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.Dp

/** Corner of a badge, as a share of its side. */
private const val BADGE_CORNER_PERCENT = 28

/** Share of the badge side the glyph takes. */
private const val GLYPH_SHARE = 0.58f

/** Strength of the light along the top of a badge, which makes it look raised. */
private const val SHINE_ALPHA = 0.28f

/** Pink at the top left of the Personalization badge. */
private const val PERSONALIZATION_FROM = 0xFFFF5F8F

/** Orange at the bottom right of the Personalization badge. */
private const val PERSONALIZATION_TO = 0xFFFF9B4A

/** Teal at the top left of the Library badge. */
private const val LIBRARY_FROM = 0xFF1FBF9F

/** Green at the bottom right of the Library badge. */
private const val LIBRARY_TO = 0xFF7AD65E

/** Blue at the top left of the Integrations badge. */
private const val INTEGRATIONS_FROM = 0xFF4F8BFF

/** Violet at the bottom right of the Integrations badge. */
private const val INTEGRATIONS_TO = 0xFF8A5CFF

/** Orange at the top left of the System badge. */
private const val SYSTEM_FROM = 0xFFFFA726

/** Yellow at the bottom right of the System badge. */
private const val SYSTEM_TO = 0xFFFFD54A

/** Slate blue at the top left of the About badge. */
private const val ABOUT_FROM = 0xFF6F86B0

/** Light slate at the bottom right of the About badge. */
private const val ABOUT_TO = 0xFFAFC2E0

/** The two colours of a category's badge, top left to bottom right: each category has its own. */
fun Category.badgeColors(): Pair<Color, Color> {
    val (from, to) = when (this) {
        Category.PERSONALIZATION -> PERSONALIZATION_FROM to PERSONALIZATION_TO
        Category.LIBRARY -> LIBRARY_FROM to LIBRARY_TO
        Category.INTEGRATIONS -> INTEGRATIONS_FROM to INTEGRATIONS_TO
        Category.SYSTEM -> SYSTEM_FROM to SYSTEM_TO
        Category.ABOUT -> ABOUT_FROM to ABOUT_TO
    }
    return Color(from) to Color(to)
}

/**
 * A rounded square in the colours of [category] with [icon] drawn white in the middle and a soft light along its top:
 * the mark of the selected category in the rail and of the focused row on the other screen.
 */
@Composable
fun CategoryBadge(category: Category, icon: ImageVector, side: Dp, modifier: Modifier = Modifier) {
    val (start, end) = category.badgeColors()
    Box(
        modifier.size(side).clip(RoundedCornerShape(BADGE_CORNER_PERCENT)).background(Brush.linearGradient(listOf(start, end))),
        contentAlignment = Alignment.Center,
    ) {
        Box(Modifier.matchParentSize().background(Brush.verticalGradient(listOf(Color.White.copy(alpha = SHINE_ALPHA), Color.Transparent))))
        Icon(icon, null, Modifier.size(side * GLYPH_SHARE), tint = Color.White)
    }
}
