package com.wxriw.dayplify.system

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.net.toUri
import com.wxriw.dayplify.MainActivity

const val ADD_ACTION = "com.wxriw.dayplify.ADD"
const val SEARCH_ACTION = "com.wxriw.dayplify.SEARCH"
internal const val CHECK_ACTION = "com.wxriw.dayplify.CHECK"
internal const val OPEN_ACTION = "com.wxriw.dayplify.OPEN"
internal const val PENDING_FLAGS = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

internal fun taskPendingIntent(context: Context, profile: String, id: String? = null, add: Boolean = false): PendingIntent {
    val intent = Intent(context, MainActivity::class.java)
        .setAction(if (add) ADD_ACTION else OPEN_ACTION)
        .setData("dayplify://task/${id.orEmpty()}?profile=$profile".toUri())
        .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP)
    return PendingIntent.getActivity(context, 0, intent, PENDING_FLAGS)
}
