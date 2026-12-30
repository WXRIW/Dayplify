package com.wxriw.dayplify.microsoft

import com.wxriw.dayplify.data.json
import com.wxriw.dayplify.data.OFFLINE
import org.json.JSONArray
import org.junit.Assert.*
import org.junit.Test

class MicrosoftTodoTest {
    private val redirect = "msauth.com.wxriw.dayplify://auth"
    private val authorize = "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?" +
        "redirect_uri=msauth.com.wxriw.dayplify%3A%2F%2Fauth&state=abc%2B123"
    private val reply = "state=abc%2B123&code=A%3DB"
    private val state = "abc+123"

    @Test fun browserRequestMustHaveTrustedOriginAndReturnAddress() {
        assertEquals(state, MicrosoftUrls.authorizationState(authorize))
        listOf(
            authorize.replace("https", "http"),
            authorize.replace(".com/", ".com@other.test/"),
            authorize.replace(".com/", ".com.other.test/"),
            authorize.replace("authorize?", "other?"),
            authorize.replace("%2Fauth", "%2Fauthx"),
            "$authorize&state=two",
            "$authorize#fragment",
            authorize.substringBefore("&state="),
            "not a URI"
        ).forEach { assertNull(MicrosoftUrls.authorizationState(it)) }
    }

    @Test fun exactCallbackAndStateAreRequiredForSuccessAndDenial() {
        assertTrue(MicrosoftUrls.accepts("$redirect?$reply", state))
        assertTrue(MicrosoftUrls.accepts("$redirect?error=access_denied&state=abc%2B123", state))
        assertFalse(MicrosoftUrls.accepts("$redirect?$reply", "other"))
        listOf(
            "other://auth", "$redirect.evil.test", "$redirect:443", "$redirect/", "$redirect/path",
            "$redirect@other.test", "msauth.com.wxriw.dayplify://user@auth"
        ).forEach { assertFalse(MicrosoftUrls.accepts("$it?$reply", state)) }
    }

    @Test fun ambiguousOrMalformedCallbacksAreIgnored() {
        assertFalse(MicrosoftUrls.accepts("$redirect?$reply" + "x".repeat(32768), state))
        listOf(
            "$reply&state=abc%2B123", "$reply&%73tate=abc%2B123", "$reply&code=second",
            "$reply&error=denied", "$reply#fragment", "code=ok", "state=abc%2B123", "state=abc%2B123&code=",
            "code=%&state=abc%2B123", "code=ok&state=abc+123"
        ).forEach { assertFalse(MicrosoftUrls.accepts("$redirect?$it", state)) }
    }

    @Test fun choicesAreBoundToDistinctListIdsAndRetainSharedFlag() {
        val rows = JSONArray()
            .put(json("id" to "a", "name" to "Same", "shared" to false))
            .put(json("id" to "b", "name" to "Same", "shared" to true))
            .put(json("id" to "a", "name" to "Same", "shared" to false))
        val granted = MicrosoftPage(OFFLINE, ImportStep.Loading).withLists(rows)
        assertEquals(ImportStep.Authorized, granted.step)
        assertTrue(granted.canChooseLists)
        assertSame(granted, granted.select(null, false))
        val initial = granted.chooseLists()
        assertEquals(ImportStep.Choose, initial.step)
        assertEquals(listOf(false, true), initial.lists.map { it.shared })
        assertTrue(initial.attachments)
        assertEquals(setOf("a", "b"), initial.selected)
        val empty = initial.select(null, false).copy(attachments = false)
        assertTrue(empty.selected.isEmpty())
        val shared = empty.select("b", true).select("unknown", true)
        assertEquals(setOf("b"), shared.selected)
        assertEquals(initial.selected, shared.select(null, true).selected)
        assertFalse(shared.attachments)
        val locked = shared.copy(step = ImportStep.Downloading)
        assertSame(locked, locked.select(null, true))
    }

    @Test fun previewFailureAllowsSmallerSelectionWithoutAnotherSignIn() {
        val progress = MicrosoftPage(OFFLINE, ImportStep.Downloading,
            lists = listOf(MicrosoftList("a", "Travel", false), MicrosoftList("b", "Shared", true)),
            selected = setOf("a", "b"), attachments = false)
        val retry = progress.failed("Too large")
        assertEquals(ImportStep.Choose, retry.step)
        assertEquals("Too large", retry.error)
        assertEquals(progress.lists, retry.lists)
        assertFalse(retry.attachments)
        assertEquals(setOf("b"), retry.select("a", false).selected)
        val write = progress.copy(step = ImportStep.Saving).failed("Could not write")
        assertEquals(ImportStep.Failed, write.step)
    }

    @Test fun jsonSaveIsAvailableEvenWhenAllItemsWereSkipped() {
        val empty = MicrosoftPage(OFFLINE, ImportStep.Review, attachments = false,
            summary = json("tasks" to 0, "lists" to 0, "skipped" to 3))
        assertFalse(empty.canConfirm)
        assertTrue(empty.canReview)
        val newItems = empty.copy(summary = json("tasks" to 2, "lists" to 1))
        for (state in listOf(JsonExport.Choosing, JsonExport.Writing)) {
            val busy = newItems.copy(export = state)
            assertFalse(busy.canConfirm)
            assertFalse(busy.canReview)
        }
        for (state in listOf(JsonExport.Idle, JsonExport.Failed, JsonExport.Saved)) {
            assertTrue(empty.copy(export = state).canReview)
            assertTrue(newItems.copy(export = state).canConfirm)
        }
        assertTrue(empty.copy(summary = json("tasks" to 0, "lists" to 1)).canConfirm)
        assertTrue(empty.copy(summary = json("tasks" to 0, "lists" to 0, "backfilled" to 3)).canConfirm)
        assertFalse(newItems.copy(step = ImportStep.Choose).canReview)
    }

    @Test fun onlyACompletedListReadCanOfferTheChoiceOfLists() {
        val profile = "target"
        for (stage in listOf(ImportStep.Browser, ImportStep.Loading)) {
            val waiting = MicrosoftPage(profile, stage)
            assertSame(waiting, waiting.chooseLists())
            val denied = waiting.failed("Denied")
            assertEquals(ImportStep.AuthorizationFailed, denied.step)
            assertEquals("Denied", denied.error)
            assertEquals(profile, denied.profile)
            assertSame(denied, denied.chooseLists())
        }
        val empty = MicrosoftPage(profile, ImportStep.Loading).withLists(JSONArray())
        assertEquals(ImportStep.Authorized, empty.step)
        assertFalse(empty.canChooseLists)
        assertSame(empty, empty.chooseLists())
    }
}
