package com.wxriw.dayplify.ui.tasks

import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import com.wxriw.dayplify.data.WorkspaceSession
import com.wxriw.dayplify.ui.DayViewModel
import java.util.UUID

internal enum class DetailResult { CLOSE, STEP_ADDED }

// The editor and its draft survive rotation via saved state. The writer runs
// in viewModelScope, so its progress and result must live just as long. Keep
// only the latest submission per editor, never a callback to an old Activity.
internal class EditorSubmission<T : Any> {
    internal data class Draft(val owner: WorkspaceSession, val id: UUID)
    private class Save<T>(val draft: Draft, val result: T? = null)
    private var save by mutableStateOf<Save<T>?>(null)

    fun busy(draft: Draft) = save?.draft == draft
    fun result(draft: Draft) = save?.takeIf { it.draft == draft }?.result

    // Called on the main thread. Reject duplicate clicks even before Compose
    // disables the button, and never let a late completion replace a newer save.
    suspend fun submit(draft: Draft, write: suspend () -> T) {
        if (busy(draft)) return
        val pending = Save<T>(draft)
        save = pending
        try {
            val result = write()
            if (save === pending) save = Save(draft, result)
        } finally {
            if (save === pending) save = null
        }
    }

    @Composable
    fun rememberDraft(vm: DayViewModel, owner: WorkspaceSession, onSaved: (T) -> Unit): Draft {
        var id by rememberSaveable { mutableStateOf(UUID.randomUUID()) }
        val draft = Draft(owner, id)
        val result = result(draft)
        LaunchedEffect(draft, result) {
            if (result != null && vm.repo.data.value?.owner === owner) {
                // A step leaves the editor open. Give its next input a fresh
                // identity, and keep the receipt if an old saved state returns.
                id = UUID.randomUUID()
                onSaved(result)
            }
        }
        return draft
    }
}
