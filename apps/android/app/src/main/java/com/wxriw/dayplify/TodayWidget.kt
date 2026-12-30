package com.wxriw.dayplify

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.drawable.Icon
import android.os.Build
import android.view.View
import android.widget.RemoteViews
import androidx.compose.ui.graphics.toArgb
import androidx.core.net.toUri
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.TODAY
import com.wxriw.dayplify.system.CHECK_ACTION
import com.wxriw.dayplify.system.PENDING_FLAGS
import com.wxriw.dayplify.system.taskPendingIntent
import com.wxriw.dayplify.ui.theme.dayplifyColors
import java.time.LocalDate

class TodayWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        runAsync(context) { refresh() }
    }

    companion object {
        fun ids(context: Context): IntArray = AppWidgetManager.getInstance(context)
            .getAppWidgetIds(ComponentName(context, TodayWidget::class.java))

        fun render(context: Context, data: Snapshot) {
            val ids = ids(context)
            if (ids.isEmpty()) return
            AppWidgetManager.getInstance(context).updateAppWidget(ids, content(context, data))
        }

        internal fun content(context: Context, data: Snapshot): RemoteViews {
            val night = context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK
            val colors = dayplifyColors(context, night == Configuration.UI_MODE_NIGHT_YES, context.appColors.dynamic)
            val rows = data.visible(TODAY, LocalDate.now()).filterNot { it.done }
            val views = RemoteViews(context.packageName, R.layout.today_widget)
            if (Build.VERSION.SDK_INT >= 31) {
                views.setColorStateList(R.id.widget_surface, "setBackgroundTintList",
                    ColorStateList.valueOf(colors.surfaceContainerLow.toArgb()))
            }
            views.setTextColor(R.id.widget_title, colors.primary.toArgb())
            views.setTextColor(R.id.widget_empty, colors.onSurfaceVariant.toArgb())
            views.setImageViewIcon(R.id.widget_add, Icon.createWithResource(context, R.drawable.ic_plus).setTint(colors.primary.toArgb()))
            views.setTextViewText(R.id.widget_title, context.getString(R.string.widget_title, rows.size))
            views.setOnClickPendingIntent(R.id.widget_title, taskPendingIntent(context, data.profile))
            views.setOnClickPendingIntent(R.id.widget_add, taskPendingIntent(context, data.profile, add = true))
            views.setViewVisibility(R.id.widget_empty, if (rows.isEmpty()) View.VISIBLE else View.GONE)
            views.removeAllViews(R.id.widget_rows)
            // Keep the completion circle a fixed size even when launcher text is enlarged.
            val circle = Icon.createWithResource(context, R.drawable.ic_widget_check).setTint(colors.primary.toArgb())
            rows.take(3).forEach { task ->
                val row = RemoteViews(context.packageName, R.layout.widget_row)
                row.setImageViewIcon(R.id.widget_done, circle)
                row.setTextColor(R.id.widget_task, colors.onSurface.toArgb())
                row.setTextViewText(R.id.widget_task, task.title)
                row.setContentDescription(R.id.widget_done, context.getString(R.string.complete_named_task, task.title))
                row.setOnClickPendingIntent(R.id.widget_task, taskPendingIntent(context, data.profile, task.id))
                val intent = Intent(context, DayReceiver::class.java).setAction(CHECK_ACTION)
                    .setData("dayplify://check/${data.profile}/${task.id}/${task.widgetVersion}".toUri())
                row.setOnClickPendingIntent(R.id.widget_done, PendingIntent.getBroadcast(context, 0, intent, PENDING_FLAGS))
                views.addView(R.id.widget_rows, row)
            }
            return views
        }
    }
}
