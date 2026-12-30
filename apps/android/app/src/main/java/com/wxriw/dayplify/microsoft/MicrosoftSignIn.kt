package com.wxriw.dayplify.microsoft

import android.app.Application
import android.content.Intent
import androidx.core.net.toUri
import com.wxriw.dayplify.R
import java.net.URI
import java.net.URLDecoder
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.withTimeoutOrNull

// URI parse errors can contain the complete request. Never surface them.
internal object MicrosoftUrls {
    const val redirect = "msauth.com.wxriw.dayplify://auth"

    private fun URI.parameters() = rawQuery.orEmpty().split('&').groupBy(
        { URLDecoder.decode(it.substringBefore('='), "UTF-8") },
        { URLDecoder.decode(it.substringAfter('=', ""), "UTF-8") }
    )

    fun authorizationState(url: String): String? = runCatching {
        val uri = URI(url)
        if (uri.scheme != "https" || uri.rawAuthority != "login.microsoftonline.com" ||
            uri.rawPath != "/common/oauth2/v2.0/authorize" || uri.rawFragment != null)
            return null
        val query = uri.parameters()
        if (query["redirect_uri"]?.singleOrNull() != redirect) return null
        query["state"]?.singleOrNull()?.takeIf { it.isNotBlank() }
    }.getOrNull()

    // The core independently verifies the redirect, state and PKCE exchange.
    fun accepts(url: String, state: String): Boolean = runCatching {
        if (url.length > 32768 || !url.startsWith("$redirect?") || state.isBlank()) return false
        val uri = URI(url)
        if (uri.rawFragment != null) return false
        val query = uri.parameters()
        val result = listOfNotNull(query["code"], query["error"]).singleOrNull()
        query["state"]?.singleOrNull() == state && !result?.singleOrNull().isNullOrBlank()
    }.getOrDefault(false)
}

// Main thread only. The ViewModel owns the wait across rotation. An old link or
// a callback after process death must never create a new import.
internal object MicrosoftSignIn {
    private class Pending(val state: String, val reply: CompletableDeferred<String>)
    private var pending: Pending? = null

    suspend fun open(app: Application, url: String): String {
        val state = MicrosoftUrls.authorizationState(url) ?: error(app.getString(R.string.microsoft_sign_in_failed))
        check(pending?.reply?.isActive != true) { app.getString(R.string.microsoft_sign_in_pending) }
        val request = Pending(state, CompletableDeferred())
        pending = request
        try {
            try {
                app.startActivity(Intent(Intent.ACTION_VIEW, url.toUri())
                    .addCategory(Intent.CATEGORY_BROWSABLE)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            } catch (_: RuntimeException) {
                error(app.getString(R.string.microsoft_browser_needed))
            }
            return withTimeoutOrNull(5 * 60_000L) { request.reply.await() }
                ?: error(app.getString(R.string.microsoft_sign_in_expired))
        } finally {
            if (pending === request) pending = null
            request.reply.cancel()
        }
    }

    fun receive(url: String): Boolean {
        val request = pending ?: return false
        return MicrosoftUrls.accepts(url, request.state) && request.reply.complete(url)
    }

    // ACTION_VIEW does not send a result on Back. A real redirect completes
    // the deferred before bringing MainActivity to the foreground.
    fun returnedWithoutReply(app: Application) {
        pending?.reply?.completeExceptionally(IllegalStateException(app.getString(R.string.microsoft_browser_closed)))
    }
}
