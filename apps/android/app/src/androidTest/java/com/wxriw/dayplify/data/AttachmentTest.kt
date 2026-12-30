package com.wxriw.dayplify.data

import android.content.ContentProvider
import android.content.ContentResolver
import android.content.ContentValues
import android.content.ContextWrapper
import android.database.MatrixCursor
import android.net.Uri
import android.os.Build
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import androidx.test.platform.app.InstrumentationRegistry
import com.wxriw.dayplify.DeviceTestApp
import com.wxriw.dayplify.R
import java.io.File
import java.util.UUID
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.*
import org.junit.Test

class AttachmentTest {
    @Test fun documentFailuresKeepTheirDetailsWithoutMaskingWorkspaceErrors() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext
        val read = java.io.FileNotFoundException("missing")
        val write = SecurityException("denied")
        for ((label, failure) in listOf(R.string.could_not_read_the_file to read, R.string.could_not_save_the_file to write)) {
            val error = runCatching { app.fileOperation(label) { throw failure } }.exceptionOrNull()
            assertEquals(app.getString(label) + "\n" + failure.message, error?.message)
            assertSame(failure, error?.cause)
        }
        val changed = IllegalStateException(app.getString(R.string.account_changed))
        val result = runCatching { app.fileOperation(R.string.could_not_save_the_file) { throw changed } }
        assertSame(changed, result.exceptionOrNull())
    }

    @Test fun namesFromDocumentProviders() {
        if (Build.VERSION.SDK_INT < 29) return // ContentResolver.wrap
        val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as DeviceTestApp
        val source = File(app.cacheDir, UUID.randomUUID().toString()).apply { writeText("invoice") }
        val provider = object : ContentProvider() {
            var name = ""
            var beforeRead: () -> Unit = {}
            override fun onCreate() = true
            override fun query(uri: Uri, projection: Array<out String>?, selection: String?,
                               selectionArgs: Array<out String>?, sortOrder: String?) =
                MatrixCursor(arrayOf(OpenableColumns.DISPLAY_NAME)).apply { addRow(arrayOf(name)) }
            override fun getType(uri: Uri) = "application/pdf"
            override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
                beforeRead()
                return ParcelFileDescriptor.open(source, ParcelFileDescriptor.MODE_READ_ONLY)
            }
            override fun insert(uri: Uri, values: ContentValues?) = null
            override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0
            override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = 0
        }
        val context = object : ContextWrapper(app) {
            override fun getContentResolver() = ContentResolver.wrap(provider)
        }
        val repo = Repository(context, File(app.scratch, "attachment-" + UUID.randomUUID()), systemIntegration = false)
        val uri = Uri.parse("content://test/invoice")
        runBlocking { repo.refresh() }
        fun attach(displayName: String): String = runBlocking {
            val id = repo.edit(repo.data.value!!.owner, null, json("title" to "invoice"))
            provider.name = displayName
            repo.attach(repo.data.value!!.owner, id, uri)
            repo.data.value!!.active.single { it.id == id }.files.single().name
        }
        try {
            val name = "a".repeat(95) + "📎.pdf"
            assertEquals(name, attach(name))
            val longName = attach("票".repeat(100) + ".pdf")
            assertTrue(longName.endsWith(".pdf"))
            assertTrue(longName.encodeToByteArray().size <= 255)

            // Simulate leaving and reopening the same workspace while a cloud
            // document is still loading. The provider must not hold the write lock.
            var switched = false
            provider.beforeRead = {
                runBlocking { withTimeout(5_000) { repo.switch(repo.data.value!!.owner, OFFLINE) } }
                switched = true
            }
            val id = runBlocking { repo.edit(repo.data.value!!.owner, null, json("title" to "other")) }
            val error = runCatching { runBlocking { repo.attach(repo.data.value!!.owner, id, uri) } }.exceptionOrNull()
            assertTrue(switched)
            assertTrue(error is IllegalStateException)
            assertTrue(repo.data.value!!.active.single { it.id == id }.files.isEmpty())
        } finally {
            source.delete()
        }
    }
}
