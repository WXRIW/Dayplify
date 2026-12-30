package com.wxriw.dayplify.ui.settings

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.outlined.Logout
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.wxriw.dayplify.data.OFFLINE
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog
import com.wxriw.dayplify.ui.components.Section
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.label
import com.wxriw.dayplify.ui.syncSummary
import java.time.Instant

@Composable
private fun LocalServerPermission(vm: DayViewModel, inForm: Boolean = false, enabled: Boolean = true) {
    if (Build.VERSION.SDK_INT < 37) return
    val context = LocalContext.current
    val permission = Manifest.permission.ACCESS_LOCAL_NETWORK
    fun hasAccess() = context.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED
    var granted by remember { mutableStateOf(hasAccess()) }
    var denied by rememberSaveable { mutableStateOf(false) }
    val request = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed ->
        granted = allowed
        denied = !allowed
    }
    LifecycleResumeEffect(context) {
        granted = hasAccess()
        if (granted) denied = false
        onPauseOrDispose { }
    }
    if (granted) return

    val resources = LocalResources.current
    fun allow() {
        if (!denied) {
            request.launch(permission)
            return
        }
        val settings = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, "package:${context.packageName}".toUri())
        runCatching { context.startActivity(settings) }.onFailure {
            vm.errors.value = resources.getString(R.string.cannot_open_system_settings_check_permissions)
        }
    }
    val title = stringResource(if (denied) R.string.local_server_settings else R.string.allow_local_server)
    val note = stringResource(if (denied) R.string.local_server_denied else R.string.local_server_description)
    if (inForm) {
        Column {
            TextButton(onClick = ::allow, enabled = enabled) { Text(title) }
            Text(note, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    } else {
        Section {
            SettingsLink(Icons.Outlined.Lan, title, note, external = true, action = ::allow)
        }
    }
}

@Composable
internal fun WorkspaceCard(vm: DayViewModel, data: Snapshot, open: (() -> Unit)? = null) {
    val context = LocalContext.current
    val colors = MaterialTheme.colorScheme
    val repo = vm.repo
    val account = data.account
    val syncing by repo.syncing.collectAsStateWithLifecycle()
    val error by repo.syncError.collectAsStateWithLifecycle()
    val lastSync by repo.lastSync.collectAsStateWithLifecycle()
    val summary = data.syncSummary(context, syncing, error != null, lastSync, compact = false)
    val link = if (open == null) Modifier else Modifier.clickable(
        role = Role.Button, onClickLabel = stringResource(R.string.manage_account), onClick = open)
    Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(24.dp),
        color = colors.primaryContainer, contentColor = colors.onPrimaryContainer) {
        Column(link.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                Box(Modifier.size(52.dp).background(colors.primary, CircleShape), contentAlignment = Alignment.Center) {
                    Icon(if (account == null) Icons.Outlined.PhoneAndroid else Icons.Outlined.PersonOutline,
                        null, Modifier.size(28.dp), tint = colors.onPrimary)
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(stringResource(if (open == null) R.string.current_workspace else R.string.accounts_and_sync),
                        style = MaterialTheme.typography.labelLarge)
                    Text(account?.username ?: stringResource(R.string.offline_workspace),
                        style = MaterialTheme.typography.titleLarge, maxLines = if (open == null) Int.MAX_VALUE else 1,
                        overflow = TextOverflow.Ellipsis)
                    if (open != null) Text(summary, style = MaterialTheme.typography.bodyMedium)
                    else if (account != null) Text(account.url, style = MaterialTheme.typography.bodyMedium)
                }
                if (open != null) Icon(Icons.AutoMirrored.Outlined.KeyboardArrowRight, null)
            }
            if (account != null && syncing) LinearProgressIndicator(Modifier.fillMaxWidth())
            if (open == null) {
                if (account == null) {
                    Text(stringResource(R.string.offline_description), style = MaterialTheme.typography.bodyMedium)
                } else {
                    if (data.pending > 0) {
                        Text(pluralStringResource(R.plurals.sync_changes, data.pending, data.pending), style = MaterialTheme.typography.bodyMedium)
                        if (data.waiting > 0) Text(stringResource(R.string.waiting_restore, data.waiting), style = MaterialTheme.typography.bodyMedium)
                    }
                    if (lastSync > 0) {
                        Text(stringResource(R.string.last_sync_value, Instant.ofEpochMilli(lastSync).label(context)), style = MaterialTheme.typography.bodyMedium)
                    } else if (data.pending == 0 && !syncing && error == null) {
                        Text(summary, style = MaterialTheme.typography.bodyMedium)
                    }
                    error?.let {
                        Surface(color = colors.errorContainer, contentColor = colors.onErrorContainer,
                            shape = MaterialTheme.shapes.medium) {
                            Text(stringResource(R.string.failed_sync, it), Modifier.fillMaxWidth().padding(12.dp),
                                style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    Button(onClick = { vm.runAction { repo.sync(data.owner) } }, enabled = !syncing) {
                        Icon(Icons.Outlined.Sync, null, Modifier.size(ButtonDefaults.IconSize))
                        Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                        Text(stringResource(if (syncing) R.string.syncing else R.string.sync_now))
                    }
                }
            }
        }
    }
}

@Composable
internal fun AccountSettings(vm: DayViewModel, data: Snapshot, add: (register: Boolean) -> Unit) {
    val resources = LocalResources.current
    val account = data.account
    var confirm by rememberSaveable(data.profile) { mutableStateOf(false) }

    WorkspaceCard(vm, data)
    if (account != null) {
        val context = LocalContext.current
        Section {
            SettingsLink(Icons.Outlined.Security, stringResource(R.string.sign_in_security),
                stringResource(R.string.sign_in_security_hint), external = true) {
                runCatching {
                    val page = requireNotNull(account.securityUrl).toUri()
                    context.startActivity(Intent(Intent.ACTION_VIEW, page))
                }.onFailure {
                    vm.errors.value = resources.getString(R.string.sign_in_security_error)
                }
            }
        }
    }
    if (data.accounts.isNotEmpty()) {
        SettingsGroup(stringResource(R.string.switch_account)) {
            if (account != null) {
                SettingsLink(Icons.Outlined.PhoneAndroid, stringResource(R.string.offline_workspace),
                    stringResource(R.string.on_this_device_only)) {
                    vm.runAction { vm.repo.switch(data.owner, OFFLINE) }
                }
            }
            data.accounts.filterNot { it == account }.forEachIndexed { index, saved ->
                if (account != null || index > 0) SettingsDivider()
                SettingsLink(Icons.Outlined.PersonOutline, saved.username, saved.url) {
                    vm.runAction { vm.repo.switch(data.owner, saved.profile) }
                }
            }
        }
    }
    SettingsGroup(stringResource(R.string.add_account)) {
        SettingsLink(Icons.Outlined.AccountCircle, stringResource(R.string.sign_in)) { add(false) }
        SettingsDivider()
        SettingsLink(Icons.Outlined.PersonAdd, stringResource(R.string.register)) { add(true) }
    }
    LocalServerPermission(vm)
    if (account != null) {
        TextButton(onClick = { confirm = true }, modifier = Modifier.fillMaxWidth(),
            colors = ButtonDefaults.textButtonColors(contentColor = MaterialTheme.colorScheme.error)) {
            Icon(Icons.AutoMirrored.Outlined.Logout, null, Modifier.size(ButtonDefaults.IconSize))
            Spacer(Modifier.width(ButtonDefaults.IconSpacing))
            Text(stringResource(R.string.sign_out))
        }
        if (confirm) PredictiveAlertDialog(
            onDismissRequest = { confirm = false },
            title = { Text(stringResource(R.string.sign_out_title, account.username)) },
            text = { Text(stringResource(R.string.sign_out_description)) },
            dismissButton = { TextButton(onClick = { confirm = false }) { Text(stringResource(R.string.cancel)) } },
            confirmButton = { TextButton(onClick = {
                confirm = false
                vm.runAction {
                    if (!vm.repo.signOut(data.owner)) vm.notices.emit(resources.getString(R.string.sign_out_offline))
                }
            }) { Text(stringResource(R.string.sign_out), color = MaterialTheme.colorScheme.error) } }
        )
    }
}

@Composable
internal fun AccountForm(vm: DayViewModel, data: Snapshot, register: Boolean, signedIn: () -> Unit) {
    val focus = LocalFocusManager.current
    var url by rememberSaveable { mutableStateOf(data.account?.url ?: data.accounts.firstOrNull()?.url.orEmpty()) }
    var username by rememberSaveable { mutableStateOf("") }
    // Never send passwords to saved instance state.
    val password = remember { TextFieldState() }
    val repeated = remember { TextFieldState() }
    val busy by vm.authenticating.collectAsStateWithLifecycle()
    val matches = !register || password.text.contentEquals(repeated.text)
    val mismatch = !matches && repeated.text.isNotEmpty()
    val ready = !busy && url.isNotBlank() && username.isNotBlank() && password.text.isNotEmpty() && matches
    val next = KeyboardOptions(imeAction = ImeAction.Next, autoCorrectEnabled = false)
    val passwordOptions = next.copy(keyboardType = KeyboardType.Password, imeAction = ImeAction.Done)
    fun submit() {
        if (!ready || vm.authenticating.value) return
        focus.clearFocus()
        vm.runAction {
            vm.authenticating.value = true
            try {
                vm.repo.authenticate(data.owner, register, url, username, password.text.toString())
                signedIn()
                if (vm.repo.data.value?.owner === data.owner) vm.runAction { vm.repo.sync(data.owner) }
            } finally {
                vm.authenticating.value = false
            }
        }
    }

    Section {
        Column(Modifier.fillMaxWidth().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(stringResource(R.string.account_description), style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(url, { url = it }, Modifier.fillMaxWidth(), singleLine = true, enabled = !busy,
                keyboardOptions = next.copy(keyboardType = KeyboardType.Uri),
                leadingIcon = { Icon(Icons.Outlined.Dns, null) },
                label = { Text(stringResource(R.string.server_address)) }, placeholder = { Text("https://…") })
            LocalServerPermission(vm, inForm = true, enabled = !busy)
            OutlinedTextField(username, { username = it }, Modifier.fillMaxWidth(), singleLine = true, enabled = !busy,
                keyboardOptions = next.copy(keyboardType = KeyboardType.Ascii),
                leadingIcon = { Icon(Icons.Outlined.PersonOutline, null) },
                label = { Text(stringResource(R.string.username)) })
            OutlinedSecureTextField(state = password, modifier = Modifier.fillMaxWidth(), enabled = !busy,
                textObfuscationMode = TextObfuscationMode.Hidden,
                keyboardOptions = if (register) passwordOptions.copy(imeAction = ImeAction.Next) else passwordOptions,
                onKeyboardAction = { performDefaultAction -> if (register) performDefaultAction() else submit() },
                leadingIcon = { Icon(Icons.Outlined.Lock, null) },
                label = { Text(stringResource(R.string.password)) })
            if (register) {
                OutlinedSecureTextField(state = repeated, modifier = Modifier.fillMaxWidth(), enabled = !busy,
                    textObfuscationMode = TextObfuscationMode.Hidden,
                    keyboardOptions = passwordOptions,
                    onKeyboardAction = { submit() },
                    leadingIcon = { Icon(Icons.Outlined.Lock, null) },
                    isError = mismatch,
                    label = { Text(stringResource(R.string.confirm_password)) })
                if (mismatch) Text(stringResource(R.string.password_mismatch), color = MaterialTheme.colorScheme.error)
                Text(stringResource(R.string.registration_rules), style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Button(onClick = ::submit, modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp), enabled = ready) {
                if (busy) {
                    CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(ButtonDefaults.IconSpacing))
                }
                Text(stringResource(if (register) R.string.register else R.string.sign_in))
            }
        }
    }
}
