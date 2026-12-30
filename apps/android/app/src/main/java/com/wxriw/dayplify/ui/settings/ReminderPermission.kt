package com.wxriw.dayplify.ui.settings

import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Alarm
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.core.net.toUri
import androidx.lifecycle.compose.LifecycleResumeEffect
import com.wxriw.dayplify.R
import com.wxriw.dayplify.system.Reminders
import com.wxriw.dayplify.ui.components.SettingRow
import com.wxriw.dayplify.ui.DayViewModel

@Composable
fun ReminderPermission(vm: DayViewModel, showAll: Boolean = false) {
    val context = LocalContext.current
    val resources = LocalResources.current
    var allowed by remember { mutableStateOf(Reminders.enabled(context)) }
    var exact by remember { mutableStateOf(Reminders.precise(context)) }
    LifecycleResumeEffect(Unit) {
        allowed = Reminders.enabled(context)
        exact = Reminders.precise(context)
        onPauseOrDispose { }
    }
    fun launch(intent: Intent) {
        runCatching { context.startActivity(intent) }.onFailure {
            vm.errors.value = resources.getString(R.string.cannot_open_system_settings_check_permissions)
        }
    }
    @Composable
    fun permissionRow(icon: ImageVector, title: String, note: String, action: () -> Unit) {
        if (showAll) SettingsLink(icon, title, note, external = true, action = action)
        else SettingRow(icon, title, note, action = action)
    }
    if (showAll || !allowed) permissionRow(Icons.Outlined.Notifications,
        stringResource(if (allowed) R.string.notifications_are_on else R.string.notifications_are_off),
        stringResource(if (allowed) R.string.manage_task_notifications else R.string.allow_dayplify_to_send_notifications_in)) {
        launch(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName))
    }
    if (Build.VERSION.SDK_INT >= 31 && (showAll || !exact)) {
        if (showAll) SettingsDivider()
        permissionRow(Icons.Outlined.Alarm,
            stringResource(if (exact) R.string.exact_alarms_allowed else R.string.reminders_may_be_delayed),
            stringResource(if (exact) R.string.reminders_can_be_scheduled_for_an else R.string.allow_alarms_and_reminders_in_system)) {
            launch(Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, "package:${context.packageName}".toUri()))
        }
    }
}
