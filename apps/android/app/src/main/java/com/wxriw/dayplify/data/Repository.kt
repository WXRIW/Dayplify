package com.wxriw.dayplify.data

import android.content.Context
import android.net.Uri
import androidx.work.*
import com.wxriw.dayplify.Native
import com.wxriw.dayplify.R
import com.wxriw.dayplify.SyncWorker
import com.wxriw.dayplify.system.Reminders
import com.wxriw.dayplify.TodayWidget
import java.io.File
import java.time.LocalDate
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import org.json.JSONObject

// Serialize uploads to a single database across A -> B -> A switches, while
// an unreachable server must not stall requests for other databases.
internal class ProfileLocks {
    private val locks = ConcurrentHashMap<String, Mutex>()
    operator fun get(owner: WorkspaceSession) = locks.getOrPut(owner.profile) { Mutex() }
}

class Repository(
    private val context: Context,
    private val directory: File = context.noBackupFilesDir,
    private val systemIntegration: Boolean = true
) {
    private val local = Mutex()
    private val network = ProfileLocks()
    private val credentials = Credentials(directory)
    private val profiles = File(directory, "Profiles")
    private lateinit var accounts: Accounts
    private lateinit var current: Core
    private val _data = MutableStateFlow<Snapshot?>(null)
    val data = _data.asStateFlow()
    val syncing = MutableStateFlow(false)
    val syncError = MutableStateFlow<String?>(null)
    val workspaceError = MutableStateFlow<String?>(null)
    val systemError = MutableStateFlow<String?>(null)
    val lastSync = MutableStateFlow(0L)

    private fun open(book: Accounts) =
        Core(context, if (book.active == null) File(directory, OFFLINE) else File(profiles, book.profile), book.active, book.owner)

    // All profile selection, writes and publication are serialized on local.
    // A deferred action must still belong to the profile that initiated it.
    private fun active(expected: WorkspaceSession? = null, item: Item? = null): Core {
        if (!::current.isInitialized) {
            accounts = context.fileOperation(R.string.could_not_read_the_file) { credentials.load() }
            current = open(accounts)
        }
        check(expected == null || current.owner.accepts(expected, item)) { context.getString(R.string.account_changed) }
        return current
    }

    private fun publish(snapshot: Snapshot) {
        _data.value = snapshot
        if (systemIntegration) {
            val reminders = runCatching { Reminders.reconcile(context, snapshot) }
            val widget = runCatching { TodayWidget.render(context, snapshot) }
            systemError.value = (reminders.exceptionOrNull() ?: widget.exceptionOrNull())?.message
        }
    }

    private fun refreshCurrent() {
        val snapshot = try {
            current.snapshot(accounts.accounts)
        } catch (e: Exception) {
            // Corruption can fail before SQLite can even read the binding.
            // On a cold start, avoid trapping the user on the loading screen.
            // An ordinary refresh error must not close a working editor.
            if (e is CancellationException || (_data.value != null && e !is WorkspaceUnavailable)) throw e
            fallBack(e)
            return
        }
        publish(snapshot)
    }

    private fun fallBack(error: Exception) {
        if (accounts.active == null) throw error
        // Keep every saved session and clear stale widgets, including when an
        // edit or a widget action discovered the missing database before reload.
        activate(accounts.select(OFFLINE))
        workspaceError.value = context.getString(R.string.account_load_error,
            error.message ?: context.getString(R.string.workspace_unavailable))
    }

    private suspend fun <T> write(origin: WorkspaceSession?, item: Item? = null, action: Core.() -> T): T = withContext(Dispatchers.IO) {
        local.withLock {
            val result = try {
                active(origin, item).action()
            } catch (e: WorkspaceUnavailable) {
                fallBack(e)
                throw e
            }
            refreshCurrent()
            result
        }
    }

    suspend fun refresh() = write(null) { Unit }
    suspend fun refreshWidgets() = withContext(Dispatchers.IO) {
        if (systemIntegration) local.withLock {
            _data.value?.let { TodayWidget.render(context, it) }
        }
    }
    suspend fun edit(origin: WorkspaceSession, item: Item?, changes: JSONObject, kind: String = "task") =
        write(origin, item) { edit(item, changes, kind) }
    suspend fun completeFromWidget(ownerProfile: String, id: String, version: String) = write(null) {
        if (ownerProfile != profile) return@write
        val task = snapshot().active.find { it.id == id } ?: return@write
        if (task.widgetVersion == version && !task.done && task.inDay(LocalDate.now())) {
            edit(task, json("done" to true))
        }
    }

    suspend fun attach(origin: WorkspaceSession, id: String, uri: Uri) = withContext(Dispatchers.IO) {
        val source = local.withLock { active(origin) }
        // Cloud providers may block. Let account switches and reminder updates
        // proceed, then commit only if the original session is still current.
        val file = source.stageAttachment(uri)
        try {
            write(origin) {
                check(this === source) { context.getString(R.string.account_changed) }
                attach(id, file)
            }
        } finally { source.discard(file) }
    }
    suspend fun export(origin: WorkspaceSession, file: Attachment, uri: Uri) = withContext(Dispatchers.IO) {
        network[origin].withLock {
            local.withLock { active(origin) }.export(file, uri) { data.value?.owner === origin }
        }
        local.withLock { if (current.owner === origin) refreshCurrent() }
    }
    suspend fun preview(origin: WorkspaceSession, uri: Uri) = withContext(Dispatchers.IO) {
        // Reading a cloud-backed document can take longer than a reminder
        // broadcast. Only confirmation requires the local write lock.
        local.withLock { active(origin) }.preview(uri)
    }
    suspend fun discard(draft: ImportDraft) = withContext(Dispatchers.IO) {
        local.withLock { active().discard(draft.file) }
    }
    suspend fun confirm(draft: ImportDraft) = write(draft.owner) { confirm(draft) }

    // Keep the same root throughout sign-in and downloads without holding the
    // write lock over network calls. Recheck the destination inside write().
    internal suspend fun microsoftSource(origin: WorkspaceSession) = withContext(Dispatchers.IO) {
        local.withLock { active(origin) }
    }
    internal suspend fun confirmMicrosoft(origin: WorkspaceSession, session: String, proof: String) = write(origin) {
        run("ms_todo_confirm", "session" to session, "proof" to proof)
    }

    fun scheduleSync() {
        if (!systemIntegration) return
        val manager = WorkManager.getInstance(context)
        if (data.value?.account == null) {
            manager.cancelUniqueWork("dayplify-sync")
            return
        }
        val request = PeriodicWorkRequestBuilder<SyncWorker>(15, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        manager.enqueueUniquePeriodicWork("dayplify-sync", ExistingPeriodicWorkPolicy.KEEP, request)
    }

    private fun activate(book: Accounts) {
        val next = open(book)
        val snapshot = next.snapshot(book.accounts)
        context.fileOperation(R.string.could_not_save_the_file) { credentials.save(book) }
        accounts = book
        current = next
        syncing.value = false
        lastSync.value = 0L
        syncError.value = null
        workspaceError.value = null
        publish(snapshot)
        // Scheduling is best effort after the credential transaction committed.
        runCatching { scheduleSync() }.onFailure { systemError.value = it.message }
    }

    suspend fun authenticate(origin: WorkspaceSession, register: Boolean, url: String, username: String, password: String) =
        withContext(Dispatchers.IO) {
            val source = local.withLock { active(origin) }
            val session = Session(Native.call(context, profiles, json(
                "op" to if (register) "register" else "login",
                "url" to url.trim(), "username" to username.trim(), "password" to password
            )))
            // A switch, cancellation or failed credential write must not leave
            // an unused login active on the server. Keep the old token until
            // the replacement has actually been saved.
            var unused: Session? = session
            try {
                local.withLock {
                    currentCoroutineContext().ensureActive()
                    check(current === source) { context.getString(R.string.account_changed) }
                    val replaced = accounts.sessionFor(session.account.profile)
                    // Renewing this login should not discard the current drafts.
                    activate(accounts.signIn(session))
                    unused = replaced
                }
            } finally {
                unused?.let { revoke(it) }
            }
        }

    suspend fun switch(origin: WorkspaceSession, target: String) = withContext(Dispatchers.IO) {
        local.withLock {
            active(origin)
            activate(accounts.select(target))
        }
    }

    suspend fun signOut(origin: WorkspaceSession) = withContext(Dispatchers.IO) {
        val former = local.withLock {
            active(origin)
            val session = checkNotNull(accounts.active)
            activate(accounts.signOut())
            session
        }
        // A server outage must not prevent removal from the device.
        revoke(former)
    }

    private fun revoke(session: Session) =
        runCatching { Native.call(context, profiles, session.authorize(json("op" to "logout"))) }.isSuccess

    suspend fun sync(origin: WorkspaceSession? = null) = withContext(Dispatchers.IO) {
        // Capture ownership before waiting behind a download or another
        // account's sync. A queued refresh must never target a newer session.
        val target = local.withLock {
            val core = active()
            if (core.profile == OFFLINE || (origin != null && origin !== core.owner)) return@withContext true
            if (syncing.value) return@withContext false
            syncing.value = true
            core
        }
        var error: String? = null
        var succeeded = false
        try {
            network[target.owner].withLock {
                if (local.withLock { current !== target }) return@withContext true
                target.sync()
                succeeded = true
            }
            true
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message?.takeIf { it.isNotBlank() } ?: context.getString(R.string.could_not_connect_to_the_server)
            false
        } finally {
            withContext(NonCancellable) {
                local.withLock {
                    if (current === target) {
                        syncing.value = false
                        if (succeeded) lastSync.value = System.currentTimeMillis()
                        if (succeeded || error != null) syncError.value = error
                        refreshCurrent()
                    }
                }
            }
        }
    }
}
