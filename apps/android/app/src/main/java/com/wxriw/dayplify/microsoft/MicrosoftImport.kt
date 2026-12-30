package com.wxriw.dayplify.microsoft

import android.app.Application
import android.content.res.Resources
import android.net.Uri
import com.wxriw.dayplify.data.Core
import com.wxriw.dayplify.data.objects
import com.wxriw.dayplify.data.Repository
import com.wxriw.dayplify.data.WorkspaceSession
import com.wxriw.dayplify.R
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import org.json.JSONArray
import org.json.JSONObject

internal fun JSONObject.importMessage(resources: Resources): String {
    val lists = getInt("lists")
    val tasks = getInt("tasks")
    val backfilled = optInt("backfilled")
    val added = resources.getString(R.string.import_complete, lists, tasks)
    if (backfilled == 0) return added
    val saved = resources.getString(R.string.source_records_saved, backfilled)
    return if (lists == 0 && tasks == 0) saved else "$added\n$saved"
}

internal data class MicrosoftList(val id: String, val name: String, val shared: Boolean)

internal enum class ImportStep {
    Browser, Loading, Authorized, AuthorizationFailed, Choose, Downloading, Review, Saving, Failed
}

internal enum class JsonExport { Idle, Choosing, Writing, Saved, Failed }

internal data class MicrosoftPage(
    val profile: String,
    val step: ImportStep,
    val lists: List<MicrosoftList> = emptyList(),
    val selected: Set<String> = emptySet(),
    val attachments: Boolean = true,
    val summary: JSONObject? = null,
    val export: JsonExport = JsonExport.Idle,
    val error: String? = null
) {
    fun withLists(rows: JSONArray): MicrosoftPage {
        val choices = rows.objects().map {
            MicrosoftList(it.getString("id"), it.getString("name"), it.getBoolean("shared"))
        }.distinctBy { it.id }
        return copy(step = ImportStep.Authorized, lists = choices, selected = choices.map { it.id }.toSet())
    }

    val canChooseLists get() = step == ImportStep.Authorized && lists.isNotEmpty()

    val exporting get() = export == JsonExport.Choosing || export == JsonExport.Writing
    val canReview get() = step == ImportStep.Review && summary != null && !exporting
    val canConfirm get() = canReview && requireNotNull(summary).run {
        getInt("tasks") + getInt("lists") + optInt("backfilled") > 0
    }

    fun chooseLists() = if (canChooseLists) copy(step = ImportStep.Choose) else this

    fun select(id: String?, checked: Boolean): MicrosoftPage {
        if (step != ImportStep.Choose) return this
        val ids = when {
            id == null -> if (checked) lists.map { it.id }.toSet() else emptySet()
            !checked -> selected - id
            lists.any { it.id == id } -> selected + id
            else -> return this
        }
        return copy(selected = ids)
    }

    // A large snapshot or a transient download failure can be retried using
    // the same Graph session and a smaller selection.
    fun failed(message: String) = when (step) {
        ImportStep.Browser, ImportStep.Loading -> MicrosoftPage(profile, ImportStep.AuthorizationFailed, error = message)
        ImportStep.Downloading -> copy(step = ImportStep.Choose, error = message)
        else -> MicrosoftPage(profile, ImportStep.Failed, error = message)
    }
}

// Owned by DayViewModel. Keep session credentials and confirmation proof out
// of the Compose model, saved instance state, intents and persistent storage.
internal class MicrosoftImport(
    private val app: Application,
    private val repo: Repository,
    private val scope: CoroutineScope,
    private val notices: MutableSharedFlow<String>
) {
    private class Connection(val core: Core, val id: String) {
        fun close() {
            // Do not wait for a blocked Graph call or the cancelled ViewModel.
            Dispatchers.IO.asExecutor().execute {
                runCatching { core.run("ms_todo_cancel", "session" to id) }
            }
        }
    }

    private val page = MutableStateFlow<MicrosoftPage?>(null)
    val state = page.asStateFlow()
    var owner: WorkspaceSession? = null
        private set
    private var connection: Connection? = null
    private var proof: String? = null
    private var job: Job? = null
    private var leftForBrowser = false

    private fun release() {
        leftForBrowser = false
        proof = null
        connection?.close()
        connection = null
    }

    fun onBackground() {
        leftForBrowser = page.value?.step == ImportStep.Browser && connection != null
    }

    fun onForeground() {
        if (leftForBrowser && page.value?.step == ImportStep.Browser) MicrosoftSignIn.returnedWithoutReply(app)
        leftForBrowser = false
    }

    fun cancel() {
        if (page.value?.step == ImportStep.Saving) return
        job?.cancel()
        release()
        owner = null
        page.value = null
    }

    private fun load(progress: MicrosoftPage, action: suspend () -> Unit) {
        page.value = progress
        job = scope.launch {
            try {
                action()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                ensureActive()
                if (repo.data.value?.owner !== owner) {
                    release()
                    owner = null
                    page.value = null
                    return@launch
                }
                // The core supplies localized, sanitized errors. Never display
                // browser/URI or JSON exception messages with request contents.
                val message = (e as? IllegalStateException)?.message
                    ?: app.getString(R.string.something_went_wrong_try_again)
                val failed = progress.failed(message)
                if (failed.step != ImportStep.Choose) release()
                page.value = failed
            }
        }
    }

    fun begin(origin: WorkspaceSession) {
        if (page.value != null) return
        owner = origin
        val initial = MicrosoftPage(origin.profile, ImportStep.Browser)
        load(initial) {
            val core = repo.microsoftSource(origin)
            val caller = currentCoroutineContext().job
            // Account for a cancellation between native creation and resuming on main.
            val request = withContext(NonCancellable) {
                val start = withContext(Dispatchers.IO) { core.run("ms_todo_start") }
                val next = Connection(core, start.getString("session"))
                if (!caller.isActive) next.close() else connection = next
                caller.ensureActive()
                start
            }
            val callback = MicrosoftSignIn.open(app, request.getString("url"))
            page.value = initial.copy(step = ImportStep.Loading)
            val choices = withContext(Dispatchers.IO) {
                core.run("ms_todo_lists", "session" to request.getString("session"), "callback" to callback)
                    .getJSONArray("lists")
            }
            page.value = initial.withLists(choices)
        }
    }

    fun signInAgain() {
        page.value?.takeIf {
            it.error != null || (it.step == ImportStep.Authorized && it.lists.isEmpty())
        } ?: return
        val origin = owner ?: return
        cancel()
        begin(origin)
    }

    fun chooseLists() {
        page.value = page.value?.chooseLists()
    }

    fun select(id: String?, checked: Boolean) {
        page.value = page.value?.select(id, checked)
    }

    fun attachments(checked: Boolean) {
        val current = page.value?.takeIf { it.step == ImportStep.Choose } ?: return
        page.value = current.copy(attachments = checked)
    }

    fun preview() {
        val selection = page.value?.takeIf { it.step == ImportStep.Choose && it.selected.isNotEmpty() } ?: return
        val bound = connection ?: return
        load(selection.copy(step = ImportStep.Downloading, error = null)) {
            val result = withContext(Dispatchers.IO) {
                bound.core.run("ms_todo_preview", "session" to bound.id,
                    "ids" to JSONArray(selection.selected), "attachments" to selection.attachments)
            }
            proof = result.getString("proof")
            page.value = selection.copy(step = ImportStep.Review, summary = result.getJSONObject("summary"), error = null)
        }
    }

    fun chooseAgain() {
        val current = page.value?.takeIf { it.canReview } ?: return
        proof = null
        page.value = current.copy(step = ImportStep.Choose, summary = null, export = JsonExport.Idle)
    }

    fun chooseExport(launch: () -> Unit) {
        val current = page.value?.takeIf { it.canReview } ?: return
        page.value = current.copy(export = JsonExport.Choosing)
        try {
            launch()
        } catch (_: RuntimeException) {
            page.value = current.copy(export = JsonExport.Failed)
        }
    }

    fun exportTo(uri: Uri?) {
        val current = page.value?.takeIf { it.export == JsonExport.Choosing } ?: return
        if (uri == null) {
            page.value = current.copy(export = JsonExport.Idle)
            return
        }
        val bound = connection ?: return
        val expected = proof ?: return
        page.value = current.copy(export = JsonExport.Writing)
        // Saving a copy never consumes the preview or its confirmation proof.
        job = scope.launch {
            val result = try {
                withContext(Dispatchers.IO) {
                    repo.microsoftSource(bound.core.owner).exportMicrosoft(bound.id, expected, uri) {
                        repo.data.value?.owner === bound.core.owner
                    }
                }
                JsonExport.Saved
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // A document provider error can include the destination URI.
                JsonExport.Failed
            }
            ensureActive()
            page.value = current.copy(export = result)
        }
    }

    fun confirm() {
        val current = page.value?.takeIf { it.canConfirm } ?: return
        val bound = connection ?: return
        val expected = proof ?: return
        load(current.copy(step = ImportStep.Saving)) {
            try {
                val result = repo.confirmMicrosoft(bound.core.owner, bound.id, expected)
                if (repo.data.value?.owner === bound.core.owner) {
                    notices.tryEmit(result.getJSONObject("summary").importMessage(app.resources))
                }
                owner = null
                page.value = null
            } finally {
                release()
            }
        }
    }
}
