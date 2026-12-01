package dev.zlauncher.pods.builtin.captures

import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.media.MediaScannerConnection
import android.net.Uri
import dev.zlauncher.core.nativecore.Capture
import dev.zlauncher.core.nativecore.CaptureKind
import java.io.File
import java.io.IOException

/** The MIME type of a capture's file, by kind and extension. */
internal fun mimeOf(capture: Capture): String {
    val ext = capture.path.substringAfterLast('.', "").lowercase()
    return when (capture.kind) {
        CaptureKind.VIDEO -> if (ext == "webm") "video/webm" else if (ext == "mkv") "video/x-matroska" else "video/mp4"
        CaptureKind.SCREENSHOT -> if (ext == "jpg" || ext == "jpeg") "image/jpeg" else if (ext == "webp") "image/webp" else "image/png"
    }
}

/** The file name a capture is exported under. */
internal fun exportName(capture: Capture): String = File(capture.path).name

/**
 * Shares a capture with the system's share sheet: the media store gives the file's content address (the capture
 * folders are shared storage it indexes), so no file provider is needed.
 */
internal fun shareCapture(context: Context, capture: Capture) {
    MediaScannerConnection.scanFile(context, arrayOf(capture.path), arrayOf(mimeOf(capture))) { _, uri ->
        if (uri == null) return@scanFile
        val send = Intent(Intent.ACTION_SEND).setType(mimeOf(capture))
            .putExtra(Intent.EXTRA_STREAM, uri)
            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        val chooser = Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        runCatching { context.startActivity(chooser) }
    }
}

/** Copies a capture to [target] (a document the user created); `false` when it could not be written. */
internal fun exportCapture(resolver: ContentResolver, capture: Capture, target: Uri): Boolean = try {
    resolver.openOutputStream(target)?.use { out -> File(capture.path).inputStream().use { it.copyTo(out) } } != null
} catch (_: IOException) {
    false
} catch (_: SecurityException) {
    false
}
