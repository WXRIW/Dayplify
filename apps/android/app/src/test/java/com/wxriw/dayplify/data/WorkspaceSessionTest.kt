package com.wxriw.dayplify.data

import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileNotFoundException
import kotlinx.coroutines.*
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.sync.withLock
import org.json.JSONArray
import org.junit.Assert.*
import org.junit.Test

class WorkspaceSessionTest {
    private val alice = "a".repeat(64)
    private val bob = "b".repeat(64)

    @Test fun missingExportCacheCannotTruncateAnExistingDocument() {
        val target = File.createTempFile("dayplify-existing", ".txt")
        try {
            target.writeText("existing document")
            val missing = File(target.parentFile, target.name + ".missing")
            assertThrows(FileNotFoundException::class.java) {
                missing.copyToDocument({ target.outputStream() }) {}
            }
            assertEquals("existing document", target.readText())
        } finally { target.delete() }
    }

    @Test fun documentExportRechecksTheWorkspaceWhenTheProviderReturns() {
        val file = File.createTempFile("dayplify-test", ".tmp")
        try {
            file.writeText("test attachment")
            val origin = WorkspaceSession(alice)
            var current = origin
            val checkOwner = { check(current === origin) }
            val sink = ByteArrayOutputStream()
            assertThrows(IllegalStateException::class.java) {
                file.copyToDocument({ current = WorkspaceSession(alice); sink }, checkOwner)
            }
            assertEquals(0, sink.size())
            // A stale callback must not even open a destination in truncate mode.
            assertThrows(IllegalStateException::class.java) {
                file.copyToDocument({ throw AssertionError("unexpected open") }, checkOwner)
            }

            current = origin
            val slow = object : ByteArrayOutputStream() {
                override fun close() {
                    super.close()
                    current = WorkspaceSession(bob)
                }
            }
            assertThrows(IllegalStateException::class.java) {
                file.copyToDocument({ slow }, checkOwner)
            }
            assertArrayEquals(file.readBytes(), slow.toByteArray())
            current = origin
            file.copyToDocument({ sink }, checkOwner)
            assertArrayEquals(file.readBytes(), sink.toByteArray())
        } finally { file.delete() }
    }

    @Test fun delayedEditsAndDraftsCannotFollowAReopenedWorkspace() {
        // Simulate independent imports of exactly the same task and heads.
        val task = json("id" to "same", "heads" to json("title" to "same-version"),
            "fields" to json("title" to "Imported"), "created" to 1, "updated" to 1)
        val raw = json("tasks" to JSONArray().put(task))
        fun snapshot(origin: WorkspaceSession) = Snapshot(raw, origin.profile, owner = origin)
        val visible = MutableStateFlow(snapshot(WorkspaceSession(alice)))
        repeat(250) {
            val before = visible.value
            val stale = before.tasks.single()
            // A normal background refresh keeps a draft editable.
            visible.value = snapshot(before.owner)
            assertTrue(visible.value.owner.accepts(before.owner, stale))
            // A stopped activity only sees the last value when it resumes.
            for (profile in listOf(bob, OFFLINE, alice)) {
                val next = snapshot(WorkspaceSession(profile))
                visible.value = next
                assertEquals(stale.id, next.tasks.single().id)
                assertFalse(next.owner.accepts(before.owner))
                assertFalse(next.owner.accepts(next.owner, stale))
                assertTrue(next.owner.accepts(next.owner, next.tasks.single()))
            }
            assertEquals(before.profile, visible.value.profile)
            assertNotSame(before.owner, visible.value.owner)
        }
    }

    @Test fun blockedSyncDoesNotBlockAnotherAccountOrRaceTheSameLibrary() = runBlocking {
        val locks = ProfileLocks()
        withTimeout(10_000) {
            repeat(100) { iteration ->
                val a = WorkspaceSession(alice)
                val b = WorkspaceSession(bob)
                val reopened = WorkspaceSession(alice)
                val finish = CompletableDeferred<Unit>()
                val stalled = launch(start = CoroutineStart.UNDISPATCHED) {
                    locks[a].withLock { finish.await() }
                }
                val pending = async(start = CoroutineStart.UNDISPATCHED) {
                    locks[reopened].withLock { reopened.accepts(a) }
                }
                assertFalse(pending.isCompleted)
                locks[b].withLock { assertTrue(locks[a].isLocked) }
                if (iteration % 2 == 0) finish.complete(Unit) else stalled.cancel()
                stalled.join()
                assertFalse(pending.await())
                assertFalse(locks[reopened].isLocked)
            }
        }
    }
}
