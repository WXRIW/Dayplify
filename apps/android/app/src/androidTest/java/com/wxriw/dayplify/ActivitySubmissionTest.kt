package com.wxriw.dayplify

import android.util.Log
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.test.platform.app.InstrumentationRegistry
import com.wxriw.dayplify.data.Core
import com.wxriw.dayplify.data.OFFLINE
import com.wxriw.dayplify.data.Repository
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.json
import com.wxriw.dayplify.ui.DayViewModel
import java.io.File
import java.time.LocalDate
import java.util.UUID
import kotlinx.coroutines.job
import kotlinx.coroutines.joinAll
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withTimeout
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.ExternalResource

class ActivitySubmissionTest {
    @get:Rule(order = 0) val profile = object : ExternalResource() {
        override fun before() {
            val app = InstrumentationRegistry.getInstrumentation().targetContext.applicationContext as DeviceTestApp
            app.directory = UUID.randomUUID().toString()
        }
    }
    @get:Rule(order = 1) val ui = createAndroidComposeRule<MainActivity>()
    private val app get() = ui.activity.application as DeviceTestApp
    private val title = "Save across rotation"
    private val quickAdd = hasTestTag("quick-add")

    private fun waitFor(matcher: SemanticsMatcher) {
        ui.waitUntil(10_000) { ui.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty() }
    }

    @Test fun recreatingDuringTaskCreationCannotSubmitTheDraftTwice() {
        waitFor(quickAdd)
        ui.onNode(quickAdd).performClick()
        waitFor(hasSetTextAction())
        ui.onNode(hasSetTextAction()).performTextInput(title)
        val reopened = submitAcrossRecreation(hasContentDescription(app.getString(R.string.save_task)))
        assertEquals(listOf(title), reopened.tasks.map { it.title })
    }

    @Test fun recreatingDuringListCreationCannotSubmitTheDraftTwice() {
        val reopened = createFromDrawer(hasText(app.getString(R.string.new_list)))
        assertEquals(listOf(title), reopened.allLists.map { it.title })
    }

    @Test fun recreatingDuringGroupCreationCannotSubmitTheDraftTwice() {
        val reopened = createFromDrawer(hasContentDescription(app.getString(R.string.new_group)))
        assertEquals(listOf(title), reopened.groups.map { it.title })
    }

    private fun createFromDrawer(action: SemanticsMatcher): Snapshot {
        waitFor(quickAdd)
        if (ui.onAllNodesWithTag("pinned-lists").fetchSemanticsNodes().isEmpty()) {
            ui.onNodeWithContentDescription(app.getString(R.string.open_lists)).performClick()
        }
        waitFor(action)
        ui.onNode(action).performScrollTo().performClick()
        val input = hasSetTextAction() and hasAnyAncestor(isDialog())
        waitFor(input)
        ui.onNode(input).performTextInput(title)
        return submitAcrossRecreation(hasText(app.getString(R.string.create)) and hasAnyAncestor(isDialog()))
    }

    @Test fun recreatingDuringStepCreationCannotSubmitTheDraftTwice() {
        waitFor(quickAdd)
        val parent = "Step parent"
        val repo = app.repository
        runBlocking {
            repo.edit(checkNotNull(repo.data.value).owner, null, json("title" to parent, "day" to LocalDate.now().toString()))
        }
        waitFor(hasText(parent) and hasClickAction())
        ui.onNodeWithText(parent).performClick()
        waitFor(hasTestTag("task-title"))
        ui.onAllNodes(hasSetTextAction())[1].performTextInput(title)
        val reopened = submitAcrossRecreation(hasContentDescription(app.getString(R.string.save_step)), step = true)
        assertEquals(listOf(title), reopened.tasks.single().steps.map { it.title })
    }

    private fun submitAcrossRecreation(save: SemanticsMatcher, step: Boolean = false): Snapshot {
        val original = ui.activity
        val repo = app.repository
        val workspace = File(File(app.scratch, app.directory), OFFLINE)
        val before = checkNotNull(repo.data.value).pending
        ui.onNode(save).assertIsEnabled()
        val vm = ui.runOnIdle { ViewModelProvider(original)[DayViewModel::class.java] }
        val scope = vm.viewModelScope.coroutineContext.job

        // Hold the same write gate used by Repository.edit. A second SQLite
        // library in this process cannot reliably block the native writer.
        val gate = Repository::class.java.getDeclaredField("local").apply { isAccessible = true }.get(repo) as Mutex
        runBlocking { withTimeout(5_000) { gate.lock() } }
        try {
            val initial = scope.children.toSet()
            ui.onNode(save).performClick()
            ui.onNode(save).assertIsNotEnabled()
            assertTrue("The first save must be pending", scope.children.any { it !in initial })
            ui.activityRule.scenario.recreate()
            val recreated = ui.activity
            assertNotSame(original, recreated)
            assertSame(vm, ui.runOnIdle { ViewModelProvider(recreated)[DayViewModel::class.java] })
            waitFor(quickAdd or save)
            ui.waitForIdle()
            // Retry while the original callback cannot possibly have run.
            // A disabled or closed sheet already prevents a second click.
            val sheet = ui.onAllNodes(save).fetchSemanticsNodes().isNotEmpty()
            val retry = ui.onAllNodes(save and isEnabled()).fetchSemanticsNodes().isNotEmpty()
            Log.i("ActivitySubmissionTest", "Recreated while blocked: sheet=$sheet, saveEnabled=$retry")
            if (retry) {
                ui.onNode(hasSetTextAction() and hasText(title)).assertExists()
                ui.onNode(save).performClick()
                ui.waitForIdle()
            }
            assertEquals(before, checkNotNull(repo.data.value).pending)
        } finally {
            gate.unlock()
        }

        // Closing the sheet or observing the first published row does not
        // guarantee that another queued write has finished. Join each action
        // including its main-thread callback before reading the database.
        runBlocking {
            withTimeout(10_000) {
                scope.children.toList().joinAll()
                repo.refresh()
            }
        }
        ui.waitForIdle()
        assertNull(vm.errors.value)
        val reopened = Core(app, workspace).snapshot()
        assertEquals("One draft must create one event", before + 1, reopened.pending)
        if (step) ui.onNode(save).assertIsNotEnabled() else ui.onNode(save).assertDoesNotExist()
        return reopened
    }
}
