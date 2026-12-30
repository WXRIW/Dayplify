package com.wxriw.dayplify.data

import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.annotation.StringRes
import com.wxriw.dayplify.Native
import com.wxriw.dayplify.R
import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.util.UUID
import org.json.JSONObject

// The cache filesystem limits a filename by UTF-8 bytes. Splitting a UTF-16
// surrogate pair can also make the Java and native paths disagree.
private fun stagedName(display: String?): String? {
    val name = display?.replace(Regex("""[\\/:\p{Cntrl}]"""), "_")
        ?.takeUnless { it.isBlank() || it == "." || it == ".." } ?: return null
    val bytes = name.encodeToByteArray()
    if (bytes.size <= 255) return name

    val extension = name.lastIndexOf('.').takeIf { it > 0 }?.let { name.substring(it) }
        ?.takeIf { it.encodeToByteArray().size <= 64 }.orEmpty()
    var end = 255 - extension.encodeToByteArray().size
    while ((bytes[end].toInt() and 0xc0) == 0x80) end--
    return bytes.decodeToString(0, end) + extension
}

internal class WorkspaceUnavailable(message: String) : IllegalStateException(message)

// Only add context to platform file errors. Keep our own validation and
// workspace errors intact, including the action the user can take next.
internal inline fun <T> Context.fileOperation(@StringRes failure: Int, action: () -> T): T = try {
    action()
} catch (e: Exception) {
    if (e !is IOException && e !is SecurityException) throw e
    val detail = e.message?.takeIf { it.isNotBlank() }?.let { "\n$it" }.orEmpty()
    throw IllegalStateException(getString(failure) + detail, e)
}

// A cloud provider can block while opening or closing a document. Check before
// opening a truncating stream and again before committing any bytes. Once a
// copy starts, finish it instead of leaving a partial file on a profile switch.
internal fun File.copyToDocument(open: () -> OutputStream, checkOwner: () -> Unit) {
    checkOwner()
    // Pin the cache file before the provider can truncate an existing document.
    inputStream().use { input ->
        checkOwner()
        open().use { output ->
            checkOwner()
            input.copyTo(output)
        }
    }
    checkOwner()
}

// Each operation keeps the same database and credentials, even across a concurrent account switch.
class Core(private val context: Context, private val root: File, private val session: Session? = null,
           val owner: WorkspaceSession = WorkspaceSession(session?.account?.profile ?: OFFLINE)) {
    val profile = session?.account?.profile ?: OFFLINE

    // The native core verifies the binding on the same connection used for
    // this operation, including offline edits and work running in the background.
    private fun call(request: JSONObject) =
        Native.call(context, root, request.put("workspace", profile))

    fun run(op: String, vararg args: Pair<String, Any?>): JSONObject =
        call(json(*args).put("op", op))

    fun snapshot(accounts: List<Account> = emptyList()): Snapshot {
        val raw = run("snapshot")
        if (session != null && !session.account.owns(raw.text("server"), raw.text("instance"))) {
            throw WorkspaceUnavailable(context.getString(R.string.workspace_unavailable))
        }
        return Snapshot(raw, profile, accounts, owner)
    }

    fun edit(item: Item?, changes: JSONObject, kind: String = "task") =
        run("edit", "kind" to kind, "id" to item?.id, "changes" to changes, "expected" to item?.heads).getString("id")

    fun sync() = call(checkNotNull(session).authorize(json("op" to "sync")))

    private fun stage(uri: Uri, limitMiB: Int): File = context.fileOperation(R.string.could_not_read_the_file) {
        val resolver = context.contentResolver
        val display = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
            if (it.moveToFirst()) it.getString(0) else null
        }
        val name = stagedName(display) ?: context.getString(R.string.attachment_default)
        val dir = File(context.cacheDir, UUID.randomUUID().toString())
        check(dir.mkdir()) { context.getString(R.string.could_not_create_a_temporary_directory) }
        val file = File(dir, name)
        try {
            resolver.openInputStream(uri)?.use { input ->
                file.outputStream().use { out ->
                    val buffer = ByteArray(65536)
                    var total = 0L
                    while (true) {
                        val count = input.read(buffer)
                        if (count < 0) break
                        total += count
                        require(total <= limitMiB * 1024L * 1024) { context.getString(R.string.file_limit, limitMiB) }
                        out.write(buffer, 0, count)
                    }
                }
            } ?: error(context.getString(R.string.could_not_read_the_file))
            file
        } catch (e: Exception) {
            discard(file)
            throw e
        }
    }

    internal fun stageAttachment(uri: Uri) = stage(uri, 25)

    internal fun attach(task: String, file: File) {
        run("attach", "id" to task, "path" to file.path)
    }

    private fun saveDocument(temp: File, uri: Uri, stillActive: () -> Boolean) = context.fileOperation(R.string.could_not_save_the_file) {
        temp.copyToDocument(open = {
            context.contentResolver.openOutputStream(uri, "wt")
                ?: error(context.getString(R.string.could_not_save_the_file))
        }) {
            check(stillActive()) { context.getString(R.string.account_changed) }
        }
    }

    fun export(attachment: Attachment, uri: Uri, stillActive: () -> Boolean) {
        val temp = context.fileOperation(R.string.could_not_save_the_file) {
            File.createTempFile("export", ".tmp", context.cacheDir)
        }
        try {
            val request = json("op" to "export", "hash" to attachment.hash, "path" to temp.path)
            // The native exporter verifies the bytes again. Supply the current
            // session so it can recover a lost cache file at the point of use.
            if (session != null) session.authorize(request)
            else check(attachment.hash in snapshot().cached) { context.getString(R.string.local_attachment_unavailable) }
            call(request)
            saveDocument(temp, uri, stillActive)
        } finally {
            temp.delete()
        }
    }

    internal fun exportMicrosoft(session: String, proof: String, uri: Uri, stillActive: () -> Boolean) {
        // The system picker returns a content URI. Give the native exporter a
        // fresh private path, then stream the completed snapshot to the provider.
        val temp = File(context.cacheDir, "todo-${UUID.randomUUID()}.json")
        try {
            run("ms_todo_export", "session" to session, "proof" to proof, "path" to temp.path)
            saveDocument(temp, uri, stillActive)
        } finally {
            temp.delete()
        }
    }

    fun preview(uri: Uri): ImportDraft {
        val file = stage(uri, 64)
        try {
            val response = run("preview_import", "path" to file.path)
            return ImportDraft(owner, file, response.getString("proof"), response.getJSONObject("summary"))
        } catch (e: Exception) {
            discard(file)
            throw e
        }
    }

    fun confirm(draft: ImportDraft) {
        run("confirm_import", "path" to draft.file.path, "proof" to draft.proof)
        discard(draft.file)
    }

    fun discard(file: File) {
        file.delete()
        file.parentFile?.delete()
    }
}

data class ImportDraft(val owner: WorkspaceSession, val file: File, val proof: String, val summary: JSONObject)
