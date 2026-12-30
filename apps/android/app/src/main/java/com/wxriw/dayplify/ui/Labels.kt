package com.wxriw.dayplify.ui

import android.content.Context
import android.text.format.DateFormat
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.SortOrder
import com.wxriw.dayplify.R
import java.time.format.DateTimeFormatter
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId

fun Snapshot.listName(context: Context, key: String) = listName(key) ?: context.getString(R.string.inbox)

internal fun Snapshot.syncSummary(context: Context, syncing: Boolean, failed: Boolean, lastSync: Long,
                                  compact: Boolean): String = when {
    account == null && compact -> context.getString(R.string.on_this_device_only)
    account == null -> context.resources.getQuantityString(R.plurals.local_task_count, active.size, active.size)
    syncing -> context.getString(R.string.syncing)
    failed -> context.getString(R.string.sync_failed)
    waiting > 0 -> context.getString(R.string.waiting_restore, waiting)
    pending > 0 -> context.resources.getQuantityString(R.plurals.sync_changes, pending, pending)
    lastSync == 0L -> context.getString(R.string.awaiting_sync)
    compact -> context.getString(R.string.synced)
    else -> context.getString(R.string.last_sync_value, Instant.ofEpochMilli(lastSync).label(context))
}

val SortOrder.labelRes: Int
    get() = when (this) {
        SortOrder.NEWEST -> R.string.date_created
        SortOrder.DUE -> R.string.sort_due_date
        SortOrder.STAR -> R.string.importance
        SortOrder.NAME -> R.string.task_name
    }

fun LocalDate.displayDate(context: Context, skeleton: String): String {
    val locale = context.resources.configuration.locales[0]
    return format(DateTimeFormatter.ofPattern(DateFormat.getBestDateTimePattern(locale, skeleton), locale))
}

fun LocalDate.label(context: Context, today: LocalDate = LocalDate.now()): String = when (this) {
    today -> context.getString(R.string.day_today)
    today.plusDays(1) -> context.getString(R.string.tomorrow)
    today.minusDays(1) -> context.getString(R.string.yesterday)
    else -> displayDate(context, if (year == today.year) "MMMEd" else "yMMMd")
}
fun Instant.label(context: Context, today: LocalDate = LocalDate.now()): String {
    val time = atZone(ZoneId.systemDefault())
    return time.toLocalDate().label(context, today) + " " + DateFormat.getTimeFormat(context).format(java.util.Date.from(this))
}
