package dev.zlauncher.status

/** Number of positions a slider of the status panel moves in a full sweep, so one D-pad step is a tenth. */
const val SLIDER_STEPS = 10

/** Lowest system brightness the panel writes (0 would switch the screen off on some devices). */
const val MIN_SYSTEM_BRIGHTNESS = 5

/** Highest value of `Settings.System.SCREEN_BRIGHTNESS`. */
const val MAX_SYSTEM_BRIGHTNESS = 255

/** Lowest window brightness, as a fraction, used when the system setting cannot be written. */
const val MIN_WINDOW_BRIGHTNESS = 0.02f

/**
 * The position of a slider with [max] positions after [delta] steps from [current], kept inside `0..max`.
 * Used by the volume slider (positions are the stream's own levels).
 */
fun stepLevel(current: Int, delta: Int, max: Int): Int = (current + delta).coerceIn(0, maxOf(max, 0))

/** The fraction `0..1` after [delta] steps of a tenth from [current], kept inside `0..1`. */
fun stepFraction(current: Float, delta: Int): Float =
    (Math.round(current * SLIDER_STEPS) + delta).coerceIn(0, SLIDER_STEPS).toFloat() / SLIDER_STEPS

/** The `Settings.System.SCREEN_BRIGHTNESS` value of a brightness [fraction] `0..1`. */
fun systemBrightnessOf(fraction: Float): Int =
    Math.round(MIN_SYSTEM_BRIGHTNESS + fraction.coerceIn(0f, 1f) * (MAX_SYSTEM_BRIGHTNESS - MIN_SYSTEM_BRIGHTNESS))

/** The brightness fraction `0..1` of a `Settings.System.SCREEN_BRIGHTNESS` [value]. */
fun brightnessFractionOf(value: Int): Float =
    ((value - MIN_SYSTEM_BRIGHTNESS).toFloat() / (MAX_SYSTEM_BRIGHTNESS - MIN_SYSTEM_BRIGHTNESS)).coerceIn(0f, 1f)

/** The window brightness of a brightness [fraction] `0..1`, never fully dark. */
fun windowBrightnessOf(fraction: Float): Float = fraction.coerceIn(MIN_WINDOW_BRIGHTNESS, 1f)

/** What a notification looks like to the panel, without any Android type, so the choice of rows is testable. */
data class NotificationRow(
    /** Key the system gives it, used to dismiss it. */
    val key: String,
    /** Name of the app that posted it. */
    val app: String,
    /** First line. */
    val title: String,
    /** Second line, may be empty. */
    val text: String,
    /** The user can dismiss it. */
    val dismissible: Boolean,
    /** It has an action to run when opened. */
    val openable: Boolean,
    /** It only stands for a group of others. */
    val groupSummary: Boolean,
    /** When it was posted, in milliseconds. */
    val postedAt: Long,
    /** Package of the app that posted it, whose icon the card shows. */
    val packageName: String = "",
)

/** The rows to show: no group summaries or empty ones, newest first. */
fun visibleRows(rows: List<NotificationRow>): List<NotificationRow> =
    rows.filter { !it.groupSummary && (it.title.isNotBlank() || it.text.isNotBlank()) }.sortedByDescending { it.postedAt }

/** The unit of a notification's age as the card writes it. */
enum class AgeUnit {
    /** Less than a minute. */
    NOW,

    /** Minutes. */
    MINUTE,

    /** Hours. */
    HOUR,

    /** Days. */
    DAY,

    /** Weeks. */
    WEEK,
}

/** An age as a [value] of one [unit]; the app writes it in its language ("6m", "2w"). */
data class NotificationAge(
    /** The unit. */
    val unit: AgeUnit,
    /** How many of it (0 for [AgeUnit.NOW]). */
    val value: Int,
)

/** Milliseconds in a minute. */
private const val MINUTE_MS = 60_000L

/** Minutes in an hour. */
private const val HOUR_MIN = 60L

/** Hours in a day. */
private const val DAY_HOURS = 24L

/** Days in a week. */
private const val WEEK_DAYS = 7L

/** How old a notification posted at [postedAt] is at [now]: the largest whole unit, never negative. */
fun ageOf(now: Long, postedAt: Long): NotificationAge {
    val minutes = (now - postedAt).coerceAtLeast(0L) / MINUTE_MS
    val hours = minutes / HOUR_MIN
    val days = hours / DAY_HOURS
    return when {
        minutes < 1 -> NotificationAge(AgeUnit.NOW, 0)
        hours < 1 -> NotificationAge(AgeUnit.MINUTE, minutes.toInt())
        days < 1 -> NotificationAge(AgeUnit.HOUR, hours.toInt())
        days < WEEK_DAYS -> NotificationAge(AgeUnit.DAY, days.toInt())
        else -> NotificationAge(AgeUnit.WEEK, (days / WEEK_DAYS).toInt())
    }
}
