package com.wxriw.dayplify.data

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class AccountsTest {
    private val a = "a".repeat(64)
    private val b = "b".repeat(64)
    private fun session(profile: String, url: String, token: String) = Session(
        json("profile" to profile, "username" to "same", "url" to url, "token" to token)
    )

    @Test fun visitsSurviveLegacyReopenAndRenewalButNotAccountRoundTrips() {
        val alice = session(a, "https://one", "a1")
        val bob = session(b, "https://two", "b1")
        val legacy = Accounts().signIn(alice).encode().apply { remove("visit") }
        val first = Accounts.decode(legacy)
        assertEquals(first.owner.visit, Accounts.decode(legacy).owner.visit)
        assertEquals(Accounts().owner.visit, Accounts().owner.visit)
        val renewed = first.signIn(session(a, "https://one", "a2"))
        assertSame(first.owner, renewed.owner)
        val returned = renewed.signIn(bob).select(OFFLINE).select(a)
        val reopened = Accounts.decode(JSONObject(returned.encode().toString()))
        assertNotEquals(first.owner.visit, returned.owner.visit)
        assertEquals(returned.owner.visit, reopened.owner.visit)
        assertEquals(returned.accounts, reopened.accounts)
        val task = json("id" to "shared", "created" to 1, "updated" to 2,
            "heads" to json("title" to "same"), "fields" to json("title" to "Same"))
        assertEquals(Item(task, returned.owner).widgetVersion, Item(task, reopened.owner).widgetVersion)
        assertNotEquals(Item(task, first.owner).widgetVersion, Item(task, returned.owner).widgetVersion)
    }

    @Test fun savedAccountsAndOfflineStateSurviveReopen() {
        val first = session(a, "https://one", "first")
        val second = session(b, "https://two", "second")
        val offline = Accounts().signIn(first).signIn(second).select(OFFLINE)
        val restored = Accounts.decode(JSONObject(offline.encode().toString()))
        assertNull(restored.active)
        assertEquals(listOf(second.account, first.account), restored.accounts)
        val auth = restored.select(a).active!!.authorize(json("op" to "sync"))
        assertEquals("https://one", auth.getString("url"))
        assertEquals("first", auth.getString("token"))
        assertFalse(first.account.toString().contains("first"))
    }

    @Test fun reauthenticationReplacesOneTokenAndSignOutOnlyRemovesThatAccount() {
        val both = Accounts().signIn(session(a, "https://one", "old")).signIn(session(b, "https://one", "other"))
        val refreshed = both.signIn(session(a, "https://one", "new"))
        assertEquals(2, refreshed.accounts.size)
        assertEquals("new", refreshed.active!!.authorize(json()).getString("token"))
        val remaining = refreshed.signOut()
        assertNull(remaining.active)
        assertEquals(b, remaining.accounts.single().profile)
        assertThrows(NoSuchElementException::class.java) { remaining.select(a) }
    }

    @Test fun onlyCoreProfileKeysAreAcceptedAsDirectories() {
        for (profile in listOf(OFFLINE, "../Offline", "a/b", "1".repeat(63), "z".repeat(64))) {
            assertThrows(IllegalArgumentException::class.java) { session(profile, "https://one", "first") }
        }
    }

    @Test fun workspaceMatchesBothTheServerAndTheAccountUuid() {
        val url = "https://sync.example.org/team"
        val instance = "abc12345-1234-5678-9012-abcdefabcdef"
        val account = Account("6343ec73157d239feaf652ca198cd71a1e0d1c7e506e0319252e31fef6e1d69d", "test", url)
        assertTrue(account.owns(url, instance))
        assertFalse(account.owns(url, "abc12345-1234-5678-9012-abcdefabcdee"))
        assertFalse(account.owns("https://sync.example.org/other", instance))
        assertFalse(account.owns(null, instance))
        assertFalse(account.owns(url, null))
        assertFalse(account.owns(null, null))
    }

    @Test fun browserLinkKeepsServerPathWithoutSendingTheSession() {
        fun page(url: String) = session(a, url, "private-token").account.securityUrl
        for (base in listOf("https://sync.example.org/team%20one", "http://localhost", "http://127.0.0.1:45821",
            "http://[::1]:45821")) {
            assertEquals("$base/account/", page(base))
            assertEquals("$base/account/", page("$base/"))
        }
        for (invalid in listOf("http://sync.example.org", "http://localhost.example.org", "file:///tmp",
            "https://user:pass@sync.example.org", "https://sync.example.org?token=value",
            "https://sync.example.org#secret", "not a URL")) {
            assertNull(page(invalid))
        }
    }
}
