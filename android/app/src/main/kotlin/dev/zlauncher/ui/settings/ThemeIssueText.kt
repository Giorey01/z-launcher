package dev.zlauncher.ui.settings

import androidx.annotation.StringRes
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.zlauncher.R
import dev.zlauncher.core.nativecore.IssueCode
import dev.zlauncher.core.nativecore.Severity
import dev.zlauncher.core.nativecore.ThemeIssue

/** The `location` the core gives to a theme or pack it could not copy into the launcher's folder. */
private const val COPY_FAILED = "copy_failed"

/** The file a location without a file name belongs to: the theme's manifest. */
private const val MANIFEST_FILE = "theme.json"

/** The text of the validator code of a theme or pack problem (RF-49); the core sends codes, never sentences. */
@StringRes
fun issueMessageRes(code: IssueCode): Int = when (code) {
    IssueCode.INVALID_JSON -> R.string.issue_invalid_json
    IssueCode.MISSING_NAME -> R.string.issue_missing_name
    IssueCode.MISSING_WALLPAPER_FILE -> R.string.issue_missing_wallpaper_file
    IssueCode.UNKNOWN_KEY -> R.string.issue_unknown_key
    IssueCode.BAD_COLOR -> R.string.issue_bad_color
    IssueCode.VALUE_CLAMPED -> R.string.issue_value_clamped
    IssueCode.UNKNOWN_ENUM_VALUE -> R.string.issue_unknown_enum_value
    IssueCode.WRONG_TYPE -> R.string.issue_wrong_type
    IssueCode.BAD_SCHEDULE -> R.string.issue_bad_schedule
    IssueCode.MISSING_ASSET_PACK -> R.string.issue_missing_asset_pack
    IssueCode.UNKNOWN_SOUND_NAME -> R.string.issue_unknown_sound_name
    IssueCode.MISSING_MUSIC_FILE -> R.string.issue_missing_music_file
}

/** The text of an issue: a failed copy has its own, every other one is told by its code. */
@StringRes
fun issueTextRes(issue: ThemeIssue): Int =
    if (issue.location == COPY_FAILED) R.string.issue_copy_failed else issueMessageRes(issue.code)

/**
 * Where the problem is, for the line under its text: the file, the JSON path in it, and the line and column of a
 * syntax error when the parser gave them. A location without a file name is in the theme's `theme.json`; a pack's
 * starts with the file (`metadata.json:$.id`).
 */
fun issueWhere(issue: ThemeIssue): String {
    if (issue.location == COPY_FAILED) return issue.source
    val location = if (issue.location.startsWith("$")) "$MANIFEST_FILE ${issue.location}" else issue.location.replaceFirst(":", " ")
    val position = if (issue.line > 0u) " (${issue.line}:${issue.column})" else ""
    return "${issue.source} · $location$position"
}

/** Whether the issue stops the theme from loading, as opposed to a warning that something was ignored or adjusted. */
fun ThemeIssue.isError(): Boolean = severity == Severity.ERROR

/** The text of the code of a failed import (ZIP or Cocoon folder); `null` for a code the app does not know. */
@StringRes
fun themeErrorRes(code: String): Int? = when (code) {
    "zip" -> R.string.theme_err_zip
    "io" -> R.string.theme_err_io
    "no_theme" -> R.string.theme_err_no_theme
    "unsafe_path" -> R.string.theme_err_unsafe_path
    "symlink" -> R.string.theme_err_symlink
    "too_many_entries" -> R.string.theme_err_too_many_entries
    "too_large" -> R.string.theme_err_too_large
    "compression_ratio" -> R.string.theme_err_compression_ratio
    "missing_manifest" -> R.string.theme_err_missing_manifest
    "builtin_theme" -> R.string.theme_err_builtin_theme
    else -> null
}

/** The problems the Settings pages show: those of the last import and the ones of the theme or pack being looked at. */
class ThemeProblems {
    /** The problems of the last import, empty when it had none. */
    var imported by mutableStateOf<List<ThemeIssue>>(emptyList())

    /** The problems on the page that lists them. */
    var shown by mutableStateOf<List<ThemeIssue>>(emptyList())
}

/** The file name offered for the export of the theme called [name]: its letters and digits, words joined by `-`. */
fun exportName(name: String): String {
    val slug = name.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }.joinToString("-")
    return slug.ifEmpty { "theme" } + ".zip"
}
