package com.wxriw.dayplify.ui.tasks

import com.wxriw.dayplify.data.WorkspaceSession
import com.wxriw.dayplify.ui.tasks.EditorSubmission.Draft
import java.io.IOException
import java.util.UUID
import kotlinx.coroutines.*
import org.junit.Assert.*
import org.junit.Test

class EditorSubmissionTest {
    @Test fun recreationDuringAndAfterWriteCannotSubmitTheSameDraftTwice() = runBlocking {
        val editor = EditorSubmission<String>()
        val owner = WorkspaceSession("A")
        repeat(100) {
            val original = Draft(owner, UUID.randomUUID())
            val restored = Draft(owner, UUID.fromString(original.id.toString()))
            val gate = CompletableDeferred<Unit>()
            var writes = 0
            val writer = launch(start = CoroutineStart.UNDISPATCHED) {
                editor.submit(original) {
                    writes++
                    gate.await()
                    "target list"
                }
            }
            assertTrue(editor.busy(restored))
            assertNull(editor.result(restored))
            editor.submit(restored) { writes++; "duplicate before completion" }
            gate.complete(Unit)
            writer.join()
            editor.submit(restored) { writes++; "duplicate after completion" }
            assertEquals("target list", editor.result(restored))
            assertEquals(1, writes)
        }
    }

    @Test fun failedOrCancelledWritesLeaveTheDraftRetryable() = runBlocking {
        val editor = EditorSubmission<String>()
        val draft = Draft(WorkspaceSession("A"), UUID.randomUUID())
        val failure = runCatching { editor.submit(draft) { throw IOException("disk full") } }
        assertTrue(failure.exceptionOrNull() is IOException)
        assertFalse(editor.busy(draft))
        assertNull(editor.result(draft))
        val writer = launch(start = CoroutineStart.UNDISPATCHED) {
            editor.submit(draft) { awaitCancellation() }
        }
        writer.cancelAndJoin()
        assertFalse(editor.busy(draft))
        editor.submit(draft) { "list" }
        assertEquals("list", editor.result(draft))
    }

    @Test fun completedStepDoesNotLockOrClearTheNextInput() = runBlocking {
        val editor = EditorSubmission<DetailResult>()
        val owner = WorkspaceSession("A")
        val first = Draft(owner, UUID.randomUUID())
        val second = Draft(owner, UUID.randomUUID())
        editor.submit(first) { DetailResult.STEP_ADDED }
        assertFalse(editor.busy(second))
        assertNull(editor.result(second))
        editor.submit(second) { DetailResult.CLOSE }
        assertEquals(DetailResult.CLOSE, editor.result(second))
        assertNull(editor.result(first))
    }

    @Test fun staleResultsCannotReplaceAnotherWorkspaceOrAReopenedAccount() = runBlocking {
        val editor = EditorSubmission<String>()
        val original = Draft(WorkspaceSession("A"), UUID.randomUUID())
        val other = original.copy(owner = WorkspaceSession("B"))
        val reopened = original.copy(owner = WorkspaceSession("A"))
        val gate = CompletableDeferred<Unit>()
        val first = launch(start = CoroutineStart.UNDISPATCHED) {
            editor.submit(original) {
                gate.await()
                "old A"
            }
        }
        assertFalse(editor.busy(other))
        editor.submit(other) { "B" }
        assertNull(editor.result(reopened))
        editor.submit(reopened) { "new A" }
        gate.complete(Unit)
        first.join()
        assertNull(editor.result(original))
        assertNull(editor.result(other))
        assertEquals("new A", editor.result(reopened))
    }
}
