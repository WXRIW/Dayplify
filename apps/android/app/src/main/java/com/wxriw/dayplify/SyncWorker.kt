package com.wxriw.dayplify

import android.content.Context
import androidx.work.CoroutineWorker
import androidx.work.WorkerParameters

class SyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = try {
        if (applicationContext.repository.sync()) Result.success() else Result.retry()
    } catch (e: Exception) {
        Result.retry()
    }
}
