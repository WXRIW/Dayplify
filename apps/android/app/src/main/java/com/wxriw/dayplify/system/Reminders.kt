package com.wxriw.dayplify.system

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.Manifest
import android.os.Build
import androidx.core.content.edit
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.DayReceiver
import com.wxriw.dayplify.R
import com.wxriw.dayplify.TodayWidget
import com.wxriw.dayplify.ui.label
import com.wxriw.dayplify.ui.listName
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

object Reminders {
    private const val CHANNEL = "task-reminders"
    private const val NOTICE = 101

    fun enabled(context: Context): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java)
        return manager.areNotificationsEnabled() &&
            manager.getNotificationChannel(CHANNEL)?.importance != NotificationManager.IMPORTANCE_NONE &&
            (Build.VERSION.SDK_INT < 33 || context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED)
    }

    fun precise(context: Context) = Build.VERSION.SDK_INT < 31 ||
        context.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()

    // One alarm points to the earliest outstanding reminder. An old intent can
    // never post stale content; every delivery reads current SQLite state.
    @android.annotation.SuppressLint("MissingPermission", "ScheduleExactAlarm")
    fun reconcile(context: Context, data: Snapshot) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        val notifications = context.getSystemService(NotificationManager::class.java)
        val owner = context.getSharedPreferences("reminder-owner", Context.MODE_PRIVATE)
        if (owner.getString("profile", null) != data.profile) {
            // This app posts only task reminders. Leave timestamps in their own
            // profile so switching back won't re-post an already delivered alert.
            notifications.cancelAll()
            owner.edit(commit = true) { putString("profile", data.profile) }
        }
        val prefs = context.getSharedPreferences("delivered-${data.profile}", Context.MODE_PRIVATE)
        val now = Instant.now()
        val live = data.active.filter { !it.done && it.reminder != null }.associateBy { it.id }
        var next: Instant? = null
        // Reconciliation runs on Dispatchers.IO. Persist delivery stamps before
        // scheduling the next alarm or letting the broadcast receiver finish.
        prefs.edit(commit = true) {
            prefs.all.forEach { (id, stamp) ->
                if (live[id]?.reminder?.toEpochMilli() != stamp) {
                    notifications.cancel(id, NOTICE)
                    remove(id)
                }
            }
            val canNotify = enabled(context)
            for ((id, task) in live) {
                val time = task.reminder ?: continue
                if (prefs.getLong(id, Long.MIN_VALUE) == time.toEpochMilli()) continue
                if (time > now) {
                    val earliest = next
                    if (earliest == null || time < earliest) next = time
                } else if (canNotify) {
                    if (time > now.minusSeconds(24 * 3600)) {
                        notifications.createNotificationChannel(NotificationChannel(
                            CHANNEL, context.getString(R.string.task_reminders), NotificationManager.IMPORTANCE_HIGH
                        ))
                        val notice = Notification.Builder(context, CHANNEL)
                            .setSmallIcon(R.drawable.ic_notify).setContentTitle(task.title)
                            .setSubText(data.listName(context, task.list))
                            .setContentText(time.label(context))
                            .setCategory(Notification.CATEGORY_REMINDER)
                            .setVisibility(Notification.VISIBILITY_PRIVATE)
                            .setContentIntent(taskPendingIntent(context, data.profile, id)).setAutoCancel(true).build()
                        notifications.notify(id, NOTICE, notice)
                    }
                    putLong(id, time.toEpochMilli())
                }
            }
        }
        // Widget rollover is independent of the next reminder. A late inexact
        // midnight alarm must never delay an exact early-morning reminder.
        val receiver = Intent(context, DayReceiver::class.java)
        val rollover = PendingIntent.getBroadcast(context, 1, receiver, PENDING_FLAGS)
        if (TodayWidget.ids(context).isEmpty()) alarms.cancel(rollover)
        else {
            val zone = ZoneId.systemDefault()
            val midnight = LocalDate.now(zone).plusDays(1).atStartOfDay(zone).toInstant()
            alarms.set(AlarmManager.RTC, midnight.toEpochMilli(), rollover)
        }
        val intent = PendingIntent.getBroadcast(context, 0, receiver, PENDING_FLAGS)
        val trigger = next ?: return alarms.cancel(intent)
        if (precise(context)) {
            try {
                alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger.toEpochMilli(), intent)
            } catch (e: SecurityException) {
                alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger.toEpochMilli(), intent)
            }
        } else {
            alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, trigger.toEpochMilli(), intent)
        }
    }
}
