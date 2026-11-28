package dev.zlauncher.backup

import dev.zlauncher.R
import dev.zlauncher.nav.UiMessage

/** The translated message for the code of a backup error of the core (`docs/spec/backup.md` section 6). */
fun backupMessage(code: String, subject: String): UiMessage = when (code) {
    "not_found" -> UiMessage(R.string.msg_backup_not_found)
    "not_a_backup" -> UiMessage(R.string.msg_backup_not_a_backup)
    "newer_format" -> UiMessage(R.string.msg_backup_newer_format)
    "damaged" -> UiMessage(R.string.msg_backup_damaged, listOf(subject.ifEmpty { "-" }))
    "unsafe_entry" -> UiMessage(R.string.msg_backup_damaged, listOf(subject))
    "too_large" -> UiMessage(R.string.msg_backup_too_large)
    "newer_database" -> UiMessage(R.string.msg_backup_newer_database)
    "no_space" -> UiMessage(R.string.msg_backup_no_space)
    "cancelled" -> UiMessage(R.string.msg_backup_cancelled)
    "busy" -> UiMessage(R.string.msg_backup_busy)
    else -> UiMessage(R.string.msg_backup_failed, listOf(code))
}
