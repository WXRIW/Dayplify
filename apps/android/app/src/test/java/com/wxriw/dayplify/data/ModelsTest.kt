package com.wxriw.dayplify.data

import java.time.Instant
import java.time.LocalDate
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class ModelsTest {
    private val date = LocalDate.of(2026, 12, 23)
    private fun raw(id: String, fields: JSONObject, time: Long = 1) =
        json("id" to id, "fields" to fields, "created" to time, "updated" to time, "heads" to json())

    @Test fun widgetDetectsStaleTitlesAndReopensDespiteTiedTimestamps() {
        fun task(title: String, done: String, notes: String) = Item(
            raw("T", json("title" to "Task", "done" to false), 42)
                .put("heads", json("title" to title, "done" to done, "notes" to notes))
        )
        val shown = task("first", "open", "v1")
        assertEquals(shown.widgetVersion, task("first", "open", "v2").widgetVersion)
        assertNotEquals(shown.widgetVersion, task("renamed", "open", "v1").widgetVersion)
        assertNotEquals(shown.widgetVersion, task("first", "reopened", "v1").widgetVersion)
    }

    @Test fun longSharedTitleEndsAtACharacterBoundary() {
        val prefix = "字".repeat(799)
        assertEquals(prefix, sharedTitle(prefix + "📚阅读"))
        assertEquals(prefix, sharedTitle(prefix + "e\u0301lan"))
        assertEquals(prefix + "A", sharedTitle(prefix + "AB"))
        assertEquals("📚阅读", sharedTitle("📚阅读"))
    }

    @Test fun listIconsLeaveTheEditableNameAndTaskTitleIntact() {
        val title = "👩🏽‍💻 工作"
        val list = raw("L", json("title" to title)).put("list_icon", json("emoji" to "👩🏽‍💻", "label" to "工作"))
        val data = Snapshot(json("lists" to JSONArray().put(list), "tasks" to JSONArray().put(raw("T", json("title" to title)))))
        assertEquals(ListIcon("👩🏽‍💻", "工作"), data.listIcon("L"))
        assertEquals(title, data.listName("L"))
        assertEquals(title, data.tasks.single().title)
        assertNull(data.tasks.single().listIcon)
        assertNull(data.listIcon(INBOX))
    }

    @Test fun completionTimeCanBeMissingOnOlderImports() {
        val row = raw("T", json("done" to true), 123)
        assertNull(Item(row).completedAt)
        assertEquals(Instant.ofEpochMilli(456), Item(row.put("completed_at", 456)).completedAt)
    }

    @Test fun legacyInvalidDatesDoNotPreventOpeningTheLibrary() {
        val fields = json("title" to "Reminder", "due" to "2026- 1-01", "remind" to "invalid")
        val state = Snapshot(json("tasks" to JSONArray().put(raw("T", fields))))
        assertTrue(state.visible(PLANNED, date).isEmpty())
        assertEquals("Reminder", state.visible(INBOX, date).single().title)
    }

    @Test fun groupingChangesOnlyTheSidebarAndKeepsOrphanedListsVisible() {
        val work = raw("G", json("title" to "工作"), 2)
        val empty = raw("E", json("title" to "阅读"))
        val deleted = raw("D", json("deleted" to true))
        val lists = JSONArray()
            .put(raw("A", json("group" to "G"), 2))
            .put(raw("B", json("group" to "G")))
            .put(raw("C", json("group" to "D")))
            .put(raw("X", json("group" to "missing")))
            .put(raw("Y", json("group" to null)))
            .put(raw("Z", json("group" to "G", "deleted" to true)))
        val raw = json("lists" to lists, "tasks" to JSONArray().put(raw("T", json("list" to "A"))))
        assertEquals(5, Snapshot(raw).listsIn(null).size)
        raw.put("groups", JSONArray().put(work).put(empty).put(deleted))
        val data = Snapshot(raw)
        assertEquals(listOf("E", "G"), data.groups.map { it.id })
        assertTrue(data.listsIn(data.groups.first()).isEmpty())
        assertEquals(listOf("B", "A"), data.listsIn(data.groups.last()).map { it.id })
        assertEquals(listOf("C", "X", "Y"), data.listsIn(null).map { it.id })
        assertEquals("T", data.visible("A", date).single().id)
        work.getJSONObject("fields").put("deleted", true)
        val ungrouped = Snapshot(raw)
        assertEquals(ungrouped.lists, ungrouped.listsIn(null))
        assertEquals("T", ungrouped.visible("A", date).single().id)
    }

    @Test fun myDayIsIndependentOfDueDate() {
        val fields = newTask(" 报销 📎 ", INBOX, date.plusDays(2), date, true, false)
        val row = Item(raw("1", fields))
        assertEquals("报销 📎", row.title)
        assertTrue(row.inDay(date))
        assertFalse(row.inDay(date.plusDays(1)))
        assertTrue(row.inDay(date.plusDays(2)))
        val changes = dayChange(false, date.plusDays(2))
        changes.keys().forEach { fields.put(it, changes.get(it)) }
        val removed = Item(raw("1", fields))
        assertFalse(removed.inDay(date.plusDays(2)))
        assertEquals(date.plusDays(2), removed.due)
    }

    @Test fun deselectingMyDayWhenCreatingATaskKeepsTodayAsTheDueDate() {
        val fields = newTask("交报告", INBOX, date, date, false, false)
        val task = Item(raw("T", fields))
        assertEquals(date, task.due)
        assertFalse(task.inDay(date))
        assertEquals(date.toString(), fields.text("excluded_day"))
    }

    @Test fun automaticMyDayFollowsDueDateWhileExplicitSelectionStaysPinned() {
        val automatic = newTask("交报告", INBOX, date, date, null, false)
        val pinned = newTask("报销", INBOX, date, date, true, false)
        assertTrue(Item(raw("A", automatic)).inDay(date))
        assertTrue(Item(raw("B", pinned)).inDay(date))
        for (fields in listOf(automatic, pinned)) fields.put("due", date.plusDays(1).toString())
        assertFalse(Item(raw("A", automatic)).inDay(date))
        assertTrue(Item(raw("B", pinned)).inDay(date))
    }

    @Test fun dateCreatedSortIgnoresEditsToCompletedTasksAndSearchResults() {
        val earlier = raw("A", json("title" to "task A", "done" to true), 1).put("updated", 10)
        val later = raw("B", json("title" to "task B", "done" to true), 2)
        val data = Snapshot(json("tasks" to JSONArray().put(earlier).put(later)))
        for (query in listOf(null, "task")) {
            assertEquals(listOf("B", "A"), data.visible(COMPLETED, date, query, SortOrder.NEWEST).map { it.id })
        }
    }

    @Test fun filtersAndSearchIncludeNestedContent() {
        val fields = newTask("机票", "L", null, date, false, true)
            .put("step:1", Step("step:1", "发票", false, 2).fields())
            .put("step:2", Step("step:2", "提交申请", true, 1).fields())
            .put("notes", "保留 PDF")
            .put("remind", "2026-12-23T16:00:00+08:00")
        val data = Snapshot(json("tasks" to JSONArray().put(raw("A", fields)),
            "lists" to JSONArray().put(raw("L", json("title" to "工作")))))
        assertEquals("工作", data.listName("L"))
        for (view in listOf(PLANNED, IMPORTANT, "L", ALL, SUGGESTIONS)) {
            assertEquals("A", data.visible(view, date).single().id)
        }
        for (query in listOf("pdf", "发票", "机票")) assertEquals("A", data.visible(TODAY, date, query).single().id)
        assertEquals(listOf("提交申请", "发票"), data.tasks.single().steps.map { it.title })
        assertEquals(Instant.parse("2026-12-23T08:00:00Z"), data.tasks.single().reminder)
    }

    @Test fun trashedListsHideContentsUntilRestored() {
        val list = raw("L", json("title" to "出差", "deleted" to true)).put("deleted_at", System.currentTimeMillis())
        val task = raw("T", newTask("车票", "L", date, date, true, true))
        val raw = json("lists" to JSONArray().put(list), "tasks" to JSONArray().put(task))
        val data = Snapshot(raw)
        assertTrue(data.active.isEmpty())
        assertTrue(data.visible(ALL, date, "车票").isEmpty())
        assertEquals("L", data.visible(TRASH, date).single().id)
        list.getJSONObject("fields").put("deleted", false)
        assertEquals("T", Snapshot(raw).visible(TODAY, date).single().id)
    }

    @Test fun sidebarCountsAndTrashKeepTheTaskParentAcrossPartialSyncAndRestore() {
        val list = raw("L", json("title" to "Travel"))
        val task = raw("T", json("title" to "Tickets", "list" to "L"))
        val raw = json("tasks" to JSONArray().put(task).put(raw("C", json("done" to true))))
        val partial = Snapshot(raw)
        assertEquals(mapOf(INBOX to 1), partial.openCounts)
        assertEquals("L", partial.visible(INBOX, date).single { !it.done }.list)
        raw.put("lists", JSONArray().put(list))
        assertEquals(mapOf("L" to 1), Snapshot(raw).openCounts)
        for (item in listOf(task, list)) {
            item.getJSONObject("fields").put("deleted", true)
            item.put("deleted_at", System.currentTimeMillis())
        }
        val deleted = Snapshot(raw)
        assertTrue(deleted.openCounts.isEmpty())
        val trashed = deleted.visible(TRASH, date).single { it.id == "T" }
        assertEquals("Travel", deleted.deletedParent(trashed)?.title)
        list.getJSONObject("fields").put("deleted", false)
        assertNull(Snapshot(raw).deletedParent(trashed))
    }

    @Test fun doneAndDeletedNeverAppearInSuggestions() {
        val removed = raw("A", json("deleted" to true)).put("deleted_at", 1)
        val done = raw("B", json("done" to true))
        val next = raw("C", json("title" to "next", "due" to "2026-12-26"))
        val data = Snapshot(json("tasks" to JSONArray().put(removed).put(done).put(next)))
        assertEquals("C", data.visible(SUGGESTIONS, date).single().id)
        assertEquals("B", data.visible(COMPLETED, date).single().id)
        assertTrue(data.visible(TRASH, date).isEmpty())
        assertEquals(listOf("C", "B"), data.visible(ALL, date, order = SortOrder.DUE).map { it.id })
    }
}
