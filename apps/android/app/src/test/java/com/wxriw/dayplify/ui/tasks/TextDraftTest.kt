package com.wxriw.dayplify.ui.tasks

import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.json
import org.junit.Assert.*
import org.junit.Test

class TextDraftTest {
    private fun task(title: String, version: String) = Item(json(
        "id" to "A", "created" to 1, "updated" to 2,
        "fields" to json("title" to title), "heads" to json("title" to version)
    ))

    @Test fun undoReleasesTheFieldAndNextEditObservesTheLatestVersion() {
        val original = task("A", "v1")
        val draft = original.editText("title", null, "A1")
        val undone = original.editText("title", draft, "A")
        assertNull(undone)
        assertEquals(TextDraft("B2", "v2"), task("B", "v2").editText("title", undone, "B2"))
    }

    @Test fun typingAfterAConcurrentChangeDoesNotSilentlyAcceptIt() {
        val draft = task("A", "v1").editText("title", null, "A1")
        assertEquals(TextDraft("A12", "v1"), task("B", "v2").editText("title", draft, "A12"))
        assertEquals(TextDraft("A12", "v2"), task("A1", "v2").editText("title", draft, "A12"))
    }

    @Test fun editingThenClearingAnAbsentNoteLeavesNoDraft() {
        val original = task("A", "v1")
        val draft = original.editText("notes", null, "note")
        assertEquals(TextDraft("note", null), draft)
        assertNull(original.editText("notes", draft, ""))
    }
}
