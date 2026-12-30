package com.wxriw.dayplify.data

import org.json.JSONArray
import org.json.JSONObject
import java.net.URI
import java.security.MessageDigest
import java.util.UUID

const val OFFLINE = "Offline"

// Only the non-secret account metadata belongs in UI snapshots.
data class Account(val profile: String, val username: String, val url: String) {
    init {
        require(profile.matches(Regex("[0-9a-f]{64}")))
    }

    // Use the same canonical URL and account UUID as the Rust profile directory.
    internal fun owns(server: String?, instance: String?): Boolean {
        if (server != url || instance.isNullOrEmpty()) return false
        return MessageDigest.getInstance("SHA-256").digest("$url\n$instance".encodeToByteArray()).toHexString() == profile
    }

    val securityUrl: String?
        get() {
            val base = runCatching { URI(url) }.getOrNull() ?: return null
            val host = base.host?.lowercase() ?: return null
            val local = host in setOf("localhost", "127.0.0.1", "[::1]", "::1")
            if (base.scheme != "https" && !(base.scheme == "http" && local)) return null
            if (base.rawUserInfo != null || base.rawQuery != null || base.rawFragment != null) return null
            return url.trimEnd('/') + "/account/"
        }
}

class Session(raw: JSONObject) {
    val account = Account(raw.getString("profile"), raw.getString("username"), raw.getString("url"))
    private val token = raw.getString("token")

    fun authorize(request: JSONObject) = request.put("url", account.url).put("token", token)
    fun encode() = authorize(json("profile" to account.profile, "username" to account.username))
}

class Accounts(
    private val saved: List<Session> = emptyList(),
    val profile: String = OFFLINE,
    // The initial offline workspace and older credentials have no visit ID.
    // Use a stable value until the first explicit workspace change.
    val owner: WorkspaceSession = WorkspaceSession(profile, UUID(0, 0))
) {
    val active = if (profile == OFFLINE) null else saved.single { it.account.profile == profile }
    val accounts = saved.map { it.account }

    fun sessionFor(id: String) = saved.singleOrNull { it.account.profile == id }
    fun select(id: String) = Accounts(saved, id, WorkspaceSession(id))
    fun signIn(session: Session) = Accounts(
        listOf(session) + saved.filterNot { it.account.profile == session.account.profile },
        session.account.profile,
        if (profile == session.account.profile) owner else WorkspaceSession(session.account.profile)
    )
    fun signOut() = Accounts(saved.filterNot { it.account.profile == profile }, OFFLINE, WorkspaceSession(OFFLINE))

    fun encode() = json("profile" to profile, "visit" to owner.visit.toString(), "sessions" to JSONArray(saved.map { it.encode() }))

    companion object {
        fun decode(raw: JSONObject): Accounts {
            val profile = raw.getString("profile")
            val visit = raw.text("visit")?.let { UUID.fromString(it) } ?: UUID(0, 0)
            return Accounts(raw.getJSONArray("sessions").objects().map(::Session), profile, WorkspaceSession(profile, visit))
        }
    }
}
