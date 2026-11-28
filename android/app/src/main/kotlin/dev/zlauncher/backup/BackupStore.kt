package dev.zlauncher.backup

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import java.io.File

/** A backup file in a [BackupStore]. */
data class StoredBackup(
    /** File name, which carries the kind and the time. */
    val name: String,
    /** Size in bytes. */
    val size: Long,
)

/** Where backups are kept: a folder on the storage or a folder reached through SAF. */
interface BackupStore {
    /** The files in the folder. */
    fun list(): List<StoredBackup>

    /** A local file holding the backup [name] (the file itself, or a copy in [work] for a SAF folder). */
    fun localCopy(name: String, work: File): File

    /** Stores the local [file] as [name], replacing a file of that name. */
    fun put(file: File, name: String)

    /** Deletes the backup [name]. */
    fun delete(name: String)

    /** Whether the core can write straight into the store's folder, returned as that folder. */
    val directory: File?
}

/** A backup folder on the storage the app can read and write as files. */
class FolderStore(override val directory: File) : BackupStore {
    /** The files of the folder. */
    override fun list(): List<StoredBackup> =
        directory.listFiles()?.filter { it.isFile }?.map { StoredBackup(it.name, it.length()) }.orEmpty()

    /** The file itself. */
    override fun localCopy(name: String, work: File): File = File(directory, name)

    /** Copies [file] into the folder, unless it is already there. */
    override fun put(file: File, name: String) {
        directory.mkdirs()
        val target = File(directory, name)
        if (file.canonicalPath != target.canonicalPath) file.copyTo(target, overwrite = true)
    }

    /** Removes the file. */
    override fun delete(name: String) {
        File(directory, name).delete()
    }
}

/** A backup folder the user granted through the system picker (a tree URI), read with the documents provider. */
class SafStore(private val context: Context, treeUri: String) : BackupStore {
    /** The tree the user picked. */
    private val tree: Uri = Uri.parse(treeUri)

    /** The document id of the folder at the root of the tree. */
    private val rootId: String = DocumentsContract.getTreeDocumentId(tree)

    /** The files of the folder, with the id of their document. */
    private fun children(): List<Triple<String, String, Long>> {
        val uri = DocumentsContract.buildChildDocumentsUriUsingTree(tree, rootId)
        val columns = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_SIZE,
        )
        val found = mutableListOf<Triple<String, String, Long>>()
        context.contentResolver.query(uri, columns, null, null, null)?.use { cursor ->
            while (cursor.moveToNext()) found += Triple(cursor.getString(0), cursor.getString(1), cursor.getLong(2))
        }
        return found
    }

    /** The document URI of the file [name], if it exists. */
    private fun documentOf(name: String): Uri? =
        children().firstOrNull { it.second == name }?.let { DocumentsContract.buildDocumentUriUsingTree(tree, it.first) }

    /** No plain folder: the core writes to a work folder and the file is copied in. */
    override val directory: File? = null

    /** The files of the folder. */
    override fun list(): List<StoredBackup> = children().map { StoredBackup(it.second, it.third) }

    /** Copies the document into [work]. */
    override fun localCopy(name: String, work: File): File {
        work.mkdirs()
        val target = File(work, name)
        val source = checkNotNull(documentOf(name)) { "backup missing: $name" }
        context.contentResolver.openInputStream(source)?.use { input -> target.outputStream().use { input.copyTo(it) } }
        return target
    }

    /** Copies [file] into the folder as a new document. */
    override fun put(file: File, name: String) {
        delete(name)
        val parent = DocumentsContract.buildDocumentUriUsingTree(tree, rootId)
        val doc = checkNotNull(DocumentsContract.createDocument(context.contentResolver, parent, "application/zip", name)) {
            "cannot create $name"
        }
        context.contentResolver.openOutputStream(doc)?.use { out -> file.inputStream().use { it.copyTo(out) } }
    }

    /** Removes the document. */
    override fun delete(name: String) {
        documentOf(name)?.let { DocumentsContract.deleteDocument(context.contentResolver, it) }
    }
}
