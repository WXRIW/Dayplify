package com.wxriw.dayplify.ui

import android.app.Application
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.mutableStateListOf
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.wxriw.dayplify.appColors
import com.wxriw.dayplify.data.ImportDraft
import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.OFFLINE
import com.wxriw.dayplify.data.WorkspaceSession
import com.wxriw.dayplify.microsoft.MicrosoftImport
import com.wxriw.dayplify.R
import com.wxriw.dayplify.repository
import com.wxriw.dayplify.ui.tasks.DetailResult
import com.wxriw.dayplify.ui.tasks.EditorSubmission
import java.time.LocalDate
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.*
import org.json.JSONObject

class DayViewModel(app: Application) : AndroidViewModel(app) {
    val repo = app.repository
    internal val taskCreation = EditorSubmission<String>()
    internal val listEdit = EditorSubmission<String>()
    internal val detailEdit = EditorSubmission<DetailResult>()
    val appColors = app.appColors
    val authenticating = MutableStateFlow(false)
    val errors = MutableStateFlow<String?>(null)
    val draft = MutableStateFlow<ImportDraft?>(null)
    val fileImportBusy = MutableStateFlow(false)
    val today = MutableStateFlow(LocalDate.now())
    val notices = MutableSharedFlow<String>(extraBufferCapacity = 4)
    internal val microsoft = MicrosoftImport(app, repo, viewModelScope, notices)

    // Several intents can arrive before the first snapshot, between frames or
    // across rotation. Keep each delivery distinct, even for identical shares.
    internal class Request(val owner: WorkspaceSession?, val intent: Intent)
    internal val pending = mutableStateListOf<Request>()

    internal fun receive(intent: Intent) {
        pending += Request(repo.data.value?.owner, intent)
    }

    override fun onCleared() {
        microsoft.cancel()
        discardDraft()
    }

    // A file picker can return after a rotation or an account switch. Retain
    // ownership of its staged copy until the preview is published or discarded.
    fun previewFile(origin: WorkspaceSession, uri: Uri) {
        if (draft.value != null || microsoft.state.value != null || fileImportBusy.value) return
        fileImportBusy.value = true
        runAction {
            try {
                val caller = currentCoroutineContext().job
                withContext(NonCancellable) {
                    val staged = repo.preview(origin, uri)
                    if (!caller.isActive || repo.data.value?.owner !== origin) repo.discard(staged)
                    else draft.value = staged
                }
            } finally { fileImportBusy.value = false }
        }
    }

    fun discardDraft() {
        val staged = draft.getAndUpdate { null } ?: return
        // Cleanup is serialized with any pending confirmation, even on exit.
        viewModelScope.launch(NonCancellable) { repo.discard(staged) }
    }

    fun confirmFile(staged: ImportDraft, saved: () -> Unit) {
        if (draft.value !== staged || fileImportBusy.value) return
        fileImportBusy.value = true
        runAction {
            try {
                repo.confirm(staged)
                if (draft.compareAndSet(staged, null) && repo.data.value?.owner === staged.owner) saved()
            } finally { fileImportBusy.value = false }
        }
    }

    fun runAction(block: suspend () -> Unit): Job {
        val origin = repo.data.value?.owner
        return viewModelScope.launch {
            try {
                block()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                if (repo.data.value?.owner === origin) {
                    errors.value = e.message?.takeIf { it.isNotBlank() }
                        ?: getApplication<Application>().getString(R.string.something_went_wrong_try_again)
                }
            }
        }
    }

    fun edit(origin: WorkspaceSession, item: Item, changes: JSONObject, kind: String = "task", saved: (String) -> Unit = {}) =
        runAction {
            val id = repo.edit(origin, item, changes, kind)
            if (repo.data.value?.owner === origin) saved(id)
        }

    suspend fun foreground() {
        runAction { repo.refresh(); repo.scheduleSync() }
        repo.data.filterNotNull().map { it.owner }.distinctUntilChanged().collectLatest { owner ->
            if (microsoft.owner !== owner) microsoft.cancel()
            if (draft.value?.owner !== owner) discardDraft()
            refreshLoop(owner)
        }
    }

    private suspend fun refreshLoop(owner: WorkspaceSession) {
        while (currentCoroutineContext().isActive) {
            val date = LocalDate.now()
            if (today.value != date) {
                today.value = date
                runAction { repo.refresh() }
            }
            if (owner.profile != OFFLINE && !repo.syncing.value) runAction { repo.sync(owner) }
            delay(20_000)
        }
    }
}
