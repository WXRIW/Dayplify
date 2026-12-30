package com.wxriw.dayplify.ui.settings

import android.content.ClipboardManager
import android.content.ClipData
import android.os.Build
import androidx.activity.compose.PredictiveBackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.*
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.core.SeekableTransitionState
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.automirrored.outlined.KeyboardArrowRight
import androidx.compose.material.icons.automirrored.outlined.OpenInNew
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.wxriw.dayplify.BuildConfig
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.microsoft.importMessage
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.BackPreview
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog
import com.wxriw.dayplify.ui.components.Section
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.theme.dayplifyColors
import com.wxriw.dayplify.ui.theme.supportsDynamicColors
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.json.JSONObject

private enum class SettingsPage(val title: Int, val parent: SettingsPage? = null) {
    Overview(R.string.settings),
    Accounts(R.string.accounts_and_sync, Overview),
    SignIn(R.string.sign_in, Accounts),
    Register(R.string.register, Accounts)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun SettingsScreen(vm: DayViewModel, data: Snapshot, preview: BackPreview, back: () -> Unit) {
    var page by rememberSaveable { mutableStateOf(SettingsPage.Overview) }
    val authenticating by vm.authenticating.collectAsStateWithLifecycle()
    val overviewScroll = rememberScrollState()
    val accountScroll = rememberScrollState()
    val background = MaterialTheme.colorScheme.surfaceContainerLow
    fun up() {
        if (authenticating) return
        val parent = page.parent
        if (parent == null) back() else page = parent
    }
    preview.Handler(enabled = page.parent == null, blocked = authenticating) { up() }
    // Scrub the existing page transition so a cancelled swipe keeps the live form, including passwords.
    val state = remember { SeekableTransitionState(page) }
    val transition = rememberTransition(state, label = "Settings")
    val scope = rememberCoroutineScope()
    LaunchedEffect(page) { state.animateTo(page) }
    PredictiveBackHandler(enabled = page.parent != null) { events ->
        val start = page
        val parent = start.parent
        try {
            events.collect { event ->
                if (page == start && parent != null && !authenticating) {
                    state.seekTo(event.progress.coerceIn(0f, 1f), parent)
                }
            }
            if (page == start && parent != null) up()
        } catch (cancelled: CancellationException) {
            if (page == start) scope.launch { state.animateTo(start) }
            throw cancelled
        }
    }
    Scaffold(modifier = Modifier.widthIn(max = 720.dp), containerColor = background, topBar = {
        TopAppBar(
            title = { Text(stringResource(page.title), maxLines = 1, overflow = TextOverflow.Ellipsis) },
            colors = TopAppBarDefaults.topAppBarColors(containerColor = background),
            navigationIcon = {
                IconButton(onClick = ::up, enabled = !authenticating) {
                    Icon(Icons.AutoMirrored.Outlined.ArrowBack, stringResource(R.string.back))
                }
            }
        )
    }) { padding ->
        transition.AnimatedContent(Modifier.fillMaxSize().padding(padding).consumeWindowInsets(padding).imePadding(),
            transitionSpec = {
                val direction = if (targetState > initialState) 1 else -1
                (fadeIn() + slideInHorizontally { direction * it / 8 }) togetherWith
                    (fadeOut() + slideOutHorizontally { -direction * it / 8 })
            }) { current ->
            val scroll = when (current) {
                SettingsPage.Overview -> overviewScroll
                SettingsPage.Accounts -> accountScroll
                else -> rememberScrollState()
            }
            Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(horizontal = 16.dp)
                .padding(top = 8.dp, bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                when (current) {
                    SettingsPage.Overview -> {
                        WorkspaceCard(vm, data) { page = SettingsPage.Accounts }
                        ColorOptions(vm.appColors.dynamic) { dynamic ->
                            vm.appColors.select(dynamic)
                            vm.runAction { vm.repo.refreshWidgets() }
                        }
                        SettingsGroup(stringResource(R.string.local_reminders)) {
                            ReminderPermission(vm, showAll = true)
                        }
                        ImportSettings(vm, data)
                        AboutSettings(vm)
                    }
                    SettingsPage.Accounts -> AccountSettings(vm, data) { register ->
                        page = if (register) SettingsPage.Register else SettingsPage.SignIn
                    }
                    SettingsPage.SignIn, SettingsPage.Register -> AccountForm(vm, data,
                        register = current == SettingsPage.Register) { page = SettingsPage.Accounts }
                }
            }
        }
    }
}

@Composable
private fun AboutSettings(vm: DayViewModel) {
    val context = LocalContext.current
    val resources = LocalResources.current
    val colors = MaterialTheme.colorScheme
    val name = stringResource(R.string.app_name)
    val version = BuildConfig.VERSION_NAME
    val platform = stringResource(R.string.android_preview)
    Column(Modifier.fillMaxWidth().padding(top = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Image(painterResource(R.drawable.icon_foreground), null, Modifier.size(52.dp))
        Column(Modifier.padding(top = 4.dp).semantics(mergeDescendants = true) {},
            horizontalAlignment = Alignment.CenterHorizontally) {
            Text(name, style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.SemiBold,
                color = colors.onSurface, textAlign = TextAlign.Center)
            Text(stringResource(R.string.app_tagline), style = MaterialTheme.typography.bodyMedium,
                color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
        }
        val copy = Modifier.clip(RoundedCornerShape(16.dp)).clickable(role = Role.Button,
            onClickLabel = stringResource(R.string.copy_version_info)) {
            vm.runAction {
                val clipboard = context.getSystemService(ClipboardManager::class.java)
                clipboard.setPrimaryClip(ClipData.newPlainText(name, "$name $version · $platform"))
                // Android 13 and later show a system clipboard confirmation.
                if (Build.VERSION.SDK_INT < 33) vm.notices.emit(resources.getString(R.string.version_copied))
            }
        }
        Row(copy.heightIn(min = 48.dp).padding(horizontal = 12.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(R.string.version_info, version, platform), Modifier.weight(1f, fill = false),
                style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
            Icon(Icons.Outlined.ContentCopy, null, Modifier.size(16.dp), tint = colors.primary)
        }
    }
}

@Composable
internal fun SettingsGroup(title: String, content: @Composable ColumnScope.() -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(title, Modifier.padding(horizontal = 16.dp).semantics { heading() },
            style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
        Section(content)
    }
}

@Composable
internal fun SettingsDivider() {
    HorizontalDivider(Modifier.padding(start = 64.dp, end = 16.dp),
        color = MaterialTheme.colorScheme.outlineVariant.copy(alpha = 0.6f))
}

@Composable
internal fun SettingsLink(icon: ImageVector, title: String, note: String? = null,
                          external: Boolean = false, enabled: Boolean = true, action: () -> Unit) {
    val colors = MaterialTheme.colorScheme
    SettingsRow(Modifier.fillMaxWidth().clickable(enabled = enabled, role = Role.Button, onClick = action),
        title, note, enabled, leading = {
            Box(Modifier.size(36.dp).background(colors.secondaryContainer, RoundedCornerShape(12.dp)),
                contentAlignment = Alignment.Center) {
                Icon(icon, null, Modifier.size(22.dp), tint = colors.onSecondaryContainer)
            }
        }) {
        Icon(if (external) Icons.AutoMirrored.Outlined.OpenInNew else Icons.AutoMirrored.Outlined.KeyboardArrowRight,
            null, Modifier.size(20.dp), tint = colors.onSurfaceVariant)
    }
}

@Composable
private fun SettingsRow(modifier: Modifier, title: String, note: String?, enabled: Boolean = true,
                        leading: @Composable () -> Unit, trailing: @Composable () -> Unit) {
    val colors = MaterialTheme.colorScheme
    Row(modifier.heightIn(min = if (note == null) 60.dp else 76.dp).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(36.dp), contentAlignment = Alignment.Center) { leading() }
        Column(Modifier.weight(1f).padding(horizontal = 16.dp, vertical = 12.dp)) {
            Text(title, style = MaterialTheme.typography.bodyLarge,
                color = if (enabled) colors.onSurface else colors.onSurfaceVariant)
            if (note != null) Text(note, style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
        }
        Box(Modifier.size(32.dp), contentAlignment = Alignment.Center) { trailing() }
    }
}

@Composable
private fun ImportSettings(vm: DayViewModel, data: Snapshot) {
    val resources = LocalResources.current
    val preview by vm.draft.collectAsStateWithLifecycle()
    val microsoft by vm.microsoft.state.collectAsStateWithLifecycle()
    val busy by vm.fileImportBusy.collectAsStateWithLifecycle()
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.previewFile(data.owner, uri)
    }

    SettingsGroup(stringResource(R.string.data_migration)) {
        if (busy) LinearProgressIndicator(Modifier.fillMaxWidth())
        SettingsLink(Icons.Outlined.CloudDownload, stringResource(R.string.microsoft_sign_in),
            stringResource(R.string.microsoft_read_only), external = true,
            enabled = !busy && preview == null && microsoft == null) {
            vm.microsoft.begin(data.owner)
        }
        SettingsDivider()
        SettingsLink(Icons.Outlined.FileOpen, stringResource(R.string.import_from_to_do),
            stringResource(R.string.preview_a_prepared_graph_json_file), enabled = !busy && preview == null && microsoft == null) {
            picker.launch(arrayOf("application/json", "text/plain", "application/octet-stream"))
        }
    }
    microsoft?.takeIf { vm.microsoft.owner === data.owner }?.let { MicrosoftImportDialog(vm.microsoft, data, it) }
    preview?.takeIf { it.owner === data.owner }?.let { draft ->
        val result = draft.summary
        fun cancel() {
            if (!busy) vm.discardDraft()
        }
        PredictiveAlertDialog(onDismissRequest = ::cancel, dismissEnabled = !busy,
            title = { Text(stringResource(R.string.import_preview)) }, text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                ImportSummary(data, result)
                Text(stringResource(R.string.keep_existing_items))
            }
        }, dismissButton = { TextButton(enabled = !busy, onClick = ::cancel) { Text(stringResource(R.string.cancel)) } },
            confirmButton = { TextButton(enabled = !busy && result.getInt("tasks") + result.getInt("lists") + result.optInt("backfilled") > 0,
                onClick = {
                    vm.confirmFile(draft) { vm.notices.tryEmit(result.importMessage(resources)) }
                }) { Text(stringResource(R.string.confirm_import)) } })
    }
}

@Composable
internal fun ImportSummary(data: Snapshot, result: JSONObject) {
    Text(stringResource(R.string.import_target, data.account?.username ?: stringResource(R.string.offline_workspace)),
        style = MaterialTheme.typography.titleSmall, color = MaterialTheme.colorScheme.primary)
    data.account?.let { Text(it.url, style = MaterialTheme.typography.bodySmall) }
    HorizontalDivider()
    mapOf("lists" to R.string.new_lists, "tasks" to R.string.new_tasks, "completed" to R.string.completed,
        "steps" to R.string.steps, "attachments" to R.string.import_attachments, "skipped" to R.string.already_imported,
        "backfilled" to R.string.import_backfilled)
        .forEach { (key, name) ->
            if (key == "backfilled" && result.optInt(key) == 0) return@forEach
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(stringResource(name), Modifier.weight(1f).alignByBaseline())
                Text(result.getInt(key).toString(), Modifier.alignByBaseline())
            }
        }
    val warnings = result.getJSONObject("warnings")
    warnings.keys().forEach { Text("$it × ${warnings.getInt(it)}", color = MaterialTheme.colorScheme.error) }
    if (data.account != null) Text(stringResource(R.string.imported_content_will_also_sync_to))
}

@Composable
private fun ColorOptions(dynamic: Boolean, select: (Boolean) -> Unit) {
    val context = LocalContext.current
    val dark = isSystemInDarkTheme()
    SettingsGroup(stringResource(R.string.app_colors)) {
        Column(Modifier.selectableGroup()) {
            for (useDynamic in listOf(false, true)) {
                val enabled = !useDynamic || supportsDynamicColors
                val selected = useDynamic == dynamic
                if (useDynamic) SettingsDivider()
                SettingsRow(Modifier.fillMaxWidth().selectable(selected, enabled = enabled, role = Role.RadioButton,
                    onClick = { if (!selected) select(useDynamic) }),
                    stringResource(if (useDynamic) R.string.material_dynamic_colors else R.string.todo_blue),
                    if (!enabled) stringResource(R.string.requires_android_12) else null, enabled,
                    leading = {
                        if (enabled) {
                            val palette = dayplifyColors(context, dark, useDynamic)
                            Column(Modifier.size(32.dp).clip(CircleShape)) {
                                Spacer(Modifier.fillMaxWidth().height(16.dp).background(palette.primary))
                                Row {
                                    Spacer(Modifier.size(16.dp).background(palette.primaryContainer))
                                    Spacer(Modifier.size(16.dp).background(palette.tertiary))
                                }
                            }
                        } else Icon(Icons.Outlined.Palette, null, tint = MaterialTheme.colorScheme.outline)
                    }
                ) { RadioButton(selected = selected, onClick = null, enabled = enabled) }
            }
        }
    }
}
