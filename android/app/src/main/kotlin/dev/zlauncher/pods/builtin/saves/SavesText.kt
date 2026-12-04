package dev.zlauncher.pods.builtin.saves

import androidx.annotation.StringRes
import dev.zlauncher.R
import java.text.DateFormat
import java.util.Date

/** The codes of the core that say an emulator's saves cannot be reached (docs/spec/saves.md section 5). */
internal val UNREACHABLE_CODES = setOf("NEEDS_ALL_FILES", "SHIZUKU_NOT_INSTALLED", "SHIZUKU_NOT_RUNNING", "SHIZUKU_NO_PERMISSION", "FOLDER_NOT_FOUND")

/** The explanation (it takes the emulator's name) of a reach code. */
@StringRes
internal fun reachRes(code: String): Int = when (code) {
    "NEEDS_ALL_FILES" -> R.string.saves_why_NEEDS_ALL_FILES
    "SHIZUKU_NOT_INSTALLED" -> R.string.saves_why_SHIZUKU_NOT_INSTALLED
    "SHIZUKU_NOT_RUNNING" -> R.string.saves_why_SHIZUKU_NOT_RUNNING
    "SHIZUKU_NO_PERMISSION" -> R.string.saves_why_SHIZUKU_NO_PERMISSION
    "FOLDER_NOT_FOUND" -> R.string.saves_why_FOLDER_NOT_FOUND
    else -> R.string.saves_why_READY
}

/** The message of each error code of the vault that has a specific one. */
private val ERROR_RES = mapOf(
    "BLOB_CORRUPT" to R.string.saves_err_BLOB_CORRUPT,
    "NO_MATCHING_FILE" to R.string.saves_err_NO_MATCHING_FILE,
    "BLOB_MISSING" to R.string.saves_err_BLOB_MISSING,
    "SAFETY_FAILED" to R.string.saves_err_SAFETY_FAILED,
    "WRITE_FAILED" to R.string.saves_err_WRITE_FAILED,
    "VERIFY_FAILED" to R.string.saves_err_VERIFY_FAILED,
    "NOT_A_SAVES_ZIP" to R.string.saves_err_NOT_A_SAVES_ZIP,
    "UNSAFE_PATH" to R.string.saves_err_UNSAFE_PATH,
    "IMPORT_TOO_LARGE" to R.string.saves_err_IMPORT_TOO_LARGE,
    "HASH_MISMATCH" to R.string.saves_err_HASH_MISMATCH,
    "TOO_LARGE" to R.string.saves_err_TOO_LARGE,
    "NO_GAME_KEY" to R.string.saves_err_NO_GAME_KEY,
    "NO_SUCH_LOCATION" to R.string.saves_err_NO_SUCH_LOCATION,
    "READ_FAILED" to R.string.saves_err_READ_FAILED,
)

/** The message of an error code of the vault; `null` when there is no specific one (then the generic one shows the code). */
@StringRes
internal fun errorRes(code: String): Int? = ERROR_RES[code]

/** The name of why a snapshot was taken. */
@StringRes
internal fun reasonRes(reason: String): Int = when (reason) {
    "session_end" -> R.string.saves_reason_session_end
    "before_restore" -> R.string.saves_reason_before_restore
    "import" -> R.string.saves_reason_import
    else -> R.string.saves_reason_manual
}

/** A moment (Unix seconds) as the user's locale writes a short date and time. */
internal fun formatMoment(seconds: Long): String =
    DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT).format(Date(seconds * MS_PER_SECOND))

/** Milliseconds in a second. */
private const val MS_PER_SECOND = 1000L

/** A size in bytes as KB, MB or GB. */
internal fun formatSize(bytes: Long): String {
    val units = listOf("B", "KB", "MB", "GB")
    var value = bytes.toDouble()
    var unit = 0
    while (value >= KILO && unit < units.lastIndex) {
        value /= KILO
        unit++
    }
    return if (unit == 0) "$bytes B" else String.format(java.util.Locale.getDefault(), "%.1f %s", value, units[unit])
}

/** Bytes in a kilobyte. */
private const val KILO = 1024.0

/** The launcher's message for an error code of the vault that reached a screen that has no dialog of its own. */
fun savesMessage(code: String): dev.zlauncher.nav.UiMessage = when {
    code in UNREACHABLE_CODES -> dev.zlauncher.nav.UiMessage(reachRes(code), listOf(""))
    errorRes(code) != null -> dev.zlauncher.nav.UiMessage(checkNotNull(errorRes(code)))
    else -> dev.zlauncher.nav.UiMessage(R.string.saves_err_generic, listOf(code))
}

/** The kind of a place the core says is not of one game only. */
internal const val SHARED = "shared"
