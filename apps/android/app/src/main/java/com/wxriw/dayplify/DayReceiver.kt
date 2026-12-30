package com.wxriw.dayplify

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.widget.Toast
import com.wxriw.dayplify.data.Repository
import com.wxriw.dayplify.system.CHECK_ACTION
import kotlinx.coroutines.*

internal fun BroadcastReceiver.runAsync(context: Context, work: suspend Repository.() -> Unit) {
    val pending = goAsync()
    CoroutineScope(Dispatchers.IO).launch {
        try {
            context.repository.work()
        } catch (e: Exception) {
            withContext(Dispatchers.Main) {
                Toast.makeText(context, context.getString(R.string.dayplify_could_not_refresh_open_the), Toast.LENGTH_SHORT).show()
            }
        } finally {
            pending.finish()
        }
    }
}

class DayReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        runAsync(context) {
            if (intent.action == CHECK_ACTION) {
                val parts = intent.data?.pathSegments.orEmpty()
                if (parts.size == 3) completeFromWidget(parts[0], parts[1], parts[2])
            } else {
                refresh()
            }
        }
    }
}
