package com.wxriw.dayplify

import android.content.Context
import com.wxriw.dayplify.data.WorkspaceUnavailable
import com.wxriw.dayplify.data.text
import java.io.File
import org.json.JSONObject

internal object Native {
    init {
        System.loadLibrary("dayplify_core")
        System.loadLibrary("dayplify_jni")
    }
    private external fun invoke(input: ByteArray): ByteArray?
    fun call(context: Context, root: File, request: JSONObject): JSONObject {
        request.put("language", context.resources.configuration.locales[0].toLanguageTag())
        val bytes = request.put("root", root.absolutePath).toString().encodeToByteArray()
        val result = invoke(bytes) ?: error(context.getString(R.string.could_not_reach_the_local_core))
        val reply = JSONObject(result.decodeToString())
        if (reply.text("error_code") == "invalid_workspace") {
            throw WorkspaceUnavailable(context.getString(R.string.workspace_unavailable))
        }
        reply.text("error")?.let { error(it) }
        return reply.optJSONObject("data") ?: JSONObject()
    }
}
