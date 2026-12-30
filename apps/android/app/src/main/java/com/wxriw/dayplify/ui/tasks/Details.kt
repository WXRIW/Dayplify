package com.wxriw.dayplify.ui.tasks

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.os.Build
import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.material.icons.automirrored.outlined.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import com.wxriw.dayplify.data.dayChange
import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.json
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.Step
import com.wxriw.dayplify.data.text
import com.wxriw.dayplify.R
import com.wxriw.dayplify.system.Reminders
import com.wxriw.dayplify.ui.BackPreview
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog
import com.wxriw.dayplify.ui.components.Section
import com.wxriw.dayplify.ui.components.SettingRow
import com.wxriw.dayplify.ui.components.SimpleAction
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.label
import com.wxriw.dayplify.ui.listName
import com.wxriw.dayplify.ui.settings.ReminderPermission
import java.time.Instant
import java.time.LocalDate
import java.util.UUID
import kotlinx.coroutines.isActive

@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun Details(vm: DayViewModel, task: Item, data: Snapshot, today: LocalDate, paneWidth: Dp, preview: BackPreview,
            switching: Boolean, cancelSwitch: () -> Unit, close: () -> Unit) {
    val context = LocalContext.current
    val resources = LocalResources.current
    val colors = MaterialTheme.colorScheme
    val split = paneWidth > 0.dp
    val titleStyle = if (split && paneWidth < 340.dp) MaterialTheme.typography.titleMedium
        else MaterialTheme.typography.titleLarge
    var titleDraft by rememberSaveable { mutableStateOf<TextDraft?>(null) }
    var notesDraft by rememberSaveable { mutableStateOf<TextDraft?>(null) }
    var step by rememberSaveable { mutableStateOf("") }
    var confirm by rememberSaveable { mutableStateOf<String?>(null) }
    // Keep this revision while draft recovery temporarily hides the dialog.
    val restored = confirm == "delete" && changedSinceOpen(task, "deleted")
    var picking by rememberSaveable { mutableStateOf(false) }
    var datePicker by rememberSaveable { mutableStateOf(false) }
    var reminderPicker by rememberSaveable { mutableStateOf(false) }
    var fileKey by rememberSaveable { mutableStateOf<String?>(null) }
    val draft = vm.detailEdit.rememberDraft(vm, data.owner) { result ->
        when (result) {
            DetailResult.CLOSE -> close()
            DetailResult.STEP_ADDED -> step = ""
        }
    }
    val saving = vm.detailEdit.busy(draft)
    val title = titleDraft?.text ?: task.title
    val notes = notesDraft?.text ?: task.notes
    val changed = title != task.title || notes != task.notes || step.isNotBlank()
    // Once a refresh matches a draft, the field is clean. Do not resurrect
    // the old draft (and its stale revision) on a later refresh.
    SideEffect {
        if (titleDraft?.text == task.title) titleDraft = null
        if (notesDraft?.text == task.notes) notesDraft = null
    }
    // Detaching a focused text field can report its previous value on blur.
    // Once the recovery dialog takes over, ignore callbacks from those fields.
    val editing by rememberUpdatedState(task in data.active)
    if (!editing) {
        if (!changed) LaunchedEffect(Unit) { close() }
        else DeletedTaskDraft(vm, title, notes, step, close)
        return
    }
    val editorScope = rememberCoroutineScope()
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
        if (it) vm.runAction { vm.repo.refresh() } else vm.notices.tryEmit(resources.getString(R.string.reminder_saved_allow_notifications_to_receive))
    }
    val attach = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) vm.runAction { vm.repo.attach(data.owner, task.id, uri) }
    }
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val file = task.files.find { it.key == fileKey }
        if (uri != null && file != null) vm.runAction {
            vm.repo.export(data.owner, file, uri)
            if (vm.repo.data.value?.owner === data.owner) vm.notices.emit(resources.getString(R.string.attachment_saved))
        }
    }
    fun save() {
        if (saving) return
        if (!changed) { close(); return }
        if (title.isBlank()) { vm.errors.value = resources.getString(R.string.enter_a_task_title); return }
        val changes = json()
        if (title != task.title) changes.put("title", title.trim())
        if (notes != task.notes) changes.put("notes", notes)
        if (step.isNotBlank()) {
            val new = Step("step:${UUID.randomUUID()}", step.trim(), false, System.currentTimeMillis())
            changes.put(new.key, new.fields())
        }
        if ((changes.has("title") && titleDraft?.revision != task.heads.text("title")) ||
            (changes.has("notes") && notesDraft?.revision != task.heads.text("notes"))) {
            vm.errors.value = resources.getString(R.string.the_title_or_note_changed_on)
            return
        }
        vm.runAction {
            vm.detailEdit.submit(draft) {
                vm.repo.edit(data.owner, task, changes)
                DetailResult.CLOSE
            }
        }
    }
    fun back() {
        if (saving) return
        if (changed) confirm = "discard" else close()
    }
    LaunchedEffect(switching, saving, changed) {
        if (switching && !saving && !changed) close()
    }
    fun addStep() {
        if (step.isBlank() || saving) return
        val new = Step("step:${UUID.randomUUID()}", step.trim(), false, System.currentTimeMillis())
        vm.runAction {
            vm.detailEdit.submit(draft) {
                vm.repo.edit(data.owner, task, json(new.key to new.fields()))
                DetailResult.STEP_ADDED
            }
        }
    }
    preview.Handler(blocked = saving, confirm = changed) { back() }
    Scaffold(
        containerColor = colors.surfaceContainerLow,
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.task_details), maxLines = 1, overflow = TextOverflow.Ellipsis,
                    style = if (split) MaterialTheme.typography.titleMedium else MaterialTheme.typography.titleLarge) },
                colors = TopAppBarDefaults.topAppBarColors(containerColor = colors.surfaceContainerLow),
                navigationIcon = {
                    if (split) SimpleAction(stringResource(R.string.close_task_details), Icons.Outlined.Close) { back() }
                    else SimpleAction(stringResource(R.string.back), Icons.AutoMirrored.Outlined.ArrowBack) { back() }
                },
                actions = {
                    IconButton(onClick = { confirm = "delete" }, enabled = !saving) {
                        Icon(Icons.Outlined.DeleteOutline, stringResource(R.string.delete_task))
                    }
                    if (changed) {
                        TextButton(onClick = { save() }, enabled = !saving) { Text(stringResource(R.string.save)) }
                    }
                }
            )
        }
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).consumeWindowInsets(padding).imePadding().verticalScroll(rememberScrollState())
            .padding(if (split) 12.dp else 16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Section {
                Row(Modifier.padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                    DoneButton(task) { vm.edit(data.owner, task, json("done" to !task.done)) }
                    TextField(title, {
                        if (editing) titleDraft = task.editText("title", titleDraft, it)
                    }, Modifier.weight(1f).testTag("task-title"), maxLines = 5, textStyle = titleStyle.copy(fontWeight = FontWeight.Medium),
                        colors = inlineColors(), readOnly = saving, placeholder = { Text(stringResource(R.string.task_title)) })
                    StarButton(task.star) { vm.edit(data.owner, task, json("star" to !task.star)) }
                }
                task.steps.forEach { child ->
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        val toggle = stringResource(if (child.done) R.string.uncomplete_step_tip else R.string.complete_step_tip)
                        Checkbox(child.done, { vm.edit(data.owner, task, json(child.key to child.copy(done = it).fields())) },
                            Modifier.semantics {
                                contentDescription = child.title
                                onClick(label = toggle, action = null)
                            })
                        Text(child.title, Modifier.weight(1f).padding(horizontal = 16.dp, vertical = 8.dp),
                            textDecoration = if (child.done) TextDecoration.LineThrough else TextDecoration.None,
                            color = if (child.done) colors.onSurfaceVariant else colors.onSurface)
                        SimpleAction(stringResource(R.string.delete_step), Icons.Outlined.Close) { vm.edit(data.owner, task, json(child.key to null)) }
                    }
                }
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = { addStep() }, enabled = step.isNotBlank() && !saving,
                        colors = IconButtonDefaults.iconButtonColors(contentColor = colors.primary)) {
                        Icon(Icons.Outlined.Add, stringResource(R.string.save_step))
                    }
                    TextField(step, { if (editing) step = it }, modifier = Modifier.weight(1f),
                        placeholder = { Text(stringResource(if (task.steps.isEmpty()) R.string.add_step else R.string.next_step)) },
                        singleLine = true, colors = inlineColors(), enabled = !saving,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                        keyboardActions = KeyboardActions(onDone = { addStep() }))
                }
            }
            Section {
                val inDay = task.inDay(today)
                SettingRow(Icons.Outlined.WbSunny, stringResource(if (inDay) R.string.added_to_my_day else R.string.add_to_my_day),
                    active = inDay, actionLabel = stringResource(if (inDay) R.string.remove_day_tip else R.string.add_day_tip)) {
                    vm.edit(data.owner, task, dayChange(!inDay, today))
                }
                val listIcon = data.listIcon(task.list)
                SettingRow(Icons.AutoMirrored.Outlined.List, listIcon?.label ?: data.listName(context, task.list),
                    stringResource(R.string.list_label), emoji = listIcon?.emoji) { picking = true }
                SettingRow(Icons.Outlined.CalendarToday, task.due?.let { stringResource(R.string.due_on, it.label(context, today)) } ?: stringResource(R.string.set_due_date),
                    active = task.due != null, removeLabel = stringResource(R.string.remove_date),
                    remove = task.due?.let { { vm.edit(data.owner, task, json("due" to null)) } }) {
                    datePicker = true
                }
                SettingRow(Icons.Outlined.NotificationsNone, task.reminder?.let { stringResource(R.string.reminder_at, it.label(context, today)) } ?: stringResource(R.string.remind_me),
                    active = task.reminder != null, removeLabel = stringResource(R.string.remove_reminder),
                    remove = task.reminder?.let { { vm.edit(data.owner, task, json("remind" to null)) } }) {
                    reminderPicker = true
                }
                if (task.reminder != null && !task.done) ReminderPermission(vm)
            }
            Section {
                task.files.forEach { file ->
                    val local = file.hash in data.cached
                    val missing = !local && data.account == null
                    val size = Formatter.formatFileSize(context, file.size)
                    val note = if (missing) size + "\n" + stringResource(R.string.local_attachment_unavailable) else size
                    val actionLabel = if (missing) null else stringResource(if (local) R.string.file_save_as else R.string.file_download)
                    val saveAs = {
                        fileKey = file.key
                        export.launch(file.name)
                    }
                    SettingRow(if (local || missing) Icons.AutoMirrored.Outlined.InsertDriveFile else Icons.Outlined.CloudDownload,
                        file.name, note, actionLabel = actionLabel, showActionLabel = true,
                        remove = { confirm = file.key }, action = if (missing) null else saveAs)
                }
                SettingRow(Icons.Outlined.AttachFile, stringResource(R.string.add_attachment), stringResource(R.string.up_to_25_mib_per_file)) { attach.launch(arrayOf("*/*")) }
            }
            Section {
                TextField(notes, {
                    if (editing) notesDraft = task.editText("notes", notesDraft, it)
                }, modifier = Modifier.fillMaxWidth().testTag("task-notes"), placeholder = { Text(stringResource(R.string.add_a_note)) },
                    minLines = 4, readOnly = saving, colors = inlineColors())
            }
            val history = task.conflicts.filter { it.optString("field") in setOf("title", "notes") }
            if (history.isNotEmpty()) Section {
                history.asReversed().forEach { conflict ->
                    SettingRow(Icons.Outlined.History, stringResource(if (conflict.optString("field") == "title") R.string.previous_title else R.string.previous_note),
                        conflict.optString("value"), actionLabel = stringResource(R.string.use_this_version)) {
                        if (conflict.optString("field") == "title") {
                            titleDraft = task.editText("title", null, conflict.optString("value"))
                        } else {
                            notesDraft = task.editText("notes", null, conflict.optString("value"))
                        }
                    }
                }
            }
            val created = stringResource(R.string.created_on, Instant.ofEpochMilli(task.created).label(context, today))
            val completed = task.completedAt?.let { stringResource(R.string.completed_on, it.label(context, today)) }
            Text(listOfNotNull(created, completed).joinToString("\n"), Modifier.align(Alignment.CenterHorizontally),
                style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
        }
    }
    if (datePicker) {
        val rescheduled = changedSinceOpen(task, "due")
        DateDialog(task.due, { datePicker = false }) {
            datePicker = false
            if (rescheduled && it != task.due) vm.errors.value = resources.getString(R.string.task_field_changed)
            else vm.edit(data.owner, task, json("due" to it.toString()))
        }
    }
    if (reminderPicker) {
        val rescheduled = changedSinceOpen(task, "remind")
        ReminderDialog(task.reminder, { reminderPicker = false }) { instant ->
            reminderPicker = false
            when {
                instant == task.reminder -> Unit
                rescheduled -> vm.errors.value = resources.getString(R.string.task_field_changed)
                instant <= Instant.now() -> vm.errors.value = resources.getString(R.string.choose_a_future_time)
                else -> vm.edit(data.owner, task, json("remind" to instant.toString())) {
                    if (editorScope.isActive && Build.VERSION.SDK_INT >= 33 && !Reminders.enabled(context)) {
                        permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                    }
                }
            }
        }
    }
    if (picking) {
        val moved = changedSinceOpen(task, "list")
        ListPicker(data, data.listKey(task), { picking = false }) {
            picking = false
            if (moved && it != task.list) vm.errors.value = resources.getString(R.string.task_field_changed)
            else vm.edit(data.owner, task, json("list" to it))
        }
    }
    val dialog = if (switching && changed && !saving) "discard" else confirm
    dialog?.let { type ->
        val stale = type != "discard" && changedSinceOpen(task, if (type == "delete") "title" else type)
        PredictiveAlertDialog(onDismissRequest = { confirm = null; cancelSwitch() }, title = {
            Text(stringResource(when (type) {
                "delete" -> R.string.delete_task_label
                "discard" -> R.string.save_changes
                else -> R.string.remove_attachment
            }))
        }, text = {
            Text(when (type) {
                "delete" -> stringResource(R.string.you_can_restore_this_task_from)
                "discard" -> stringResource(R.string.you_have_unsaved_changes_to_the)
                else -> stringResource(R.string.delete_file_prompt, task.files.find { it.key == type }?.name.orEmpty())
            }, Modifier.verticalScroll(rememberScrollState()))
        }, dismissButton = {
            // Let Material wrap each action independently at large font sizes.
            if (type == "discard") {
                TextButton(onClick = { confirm = null; close() }) { Text(stringResource(R.string.discard_changes)) }
            }
            TextButton(onClick = { confirm = null; cancelSwitch() }) { Text(stringResource(R.string.cancel)) }
        }, confirmButton = {
            TextButton(modifier = Modifier.testTag("confirm-task-change"), onClick = {
                confirm = null
                if (type == "delete" && restored) vm.errors.value = resources.getString(R.string.item_restored)
                else if (stale) vm.errors.value = resources.getString(R.string.task_field_changed)
                else when (type) {
                    "delete" -> vm.edit(data.owner, task, json("deleted" to true)) { close() }
                    "discard" -> save()
                    else -> vm.edit(data.owner, task, json(type to null))
                }
            }) {
                Text(stringResource(when (type) {
                    "delete" -> R.string.delete
                    "discard" -> R.string.save
                    else -> R.string.remove
                }))
            }
        })
    }
}

@Composable
private fun DeletedTaskDraft(vm: DayViewModel, title: String, notes: String, step: String, close: () -> Unit) {
    val text = listOf(title, notes, step).filter { it.isNotEmpty() }.joinToString("\n\n")
    DeletedDraft(vm, stringResource(R.string.deleted_task_draft), text, close) {
        Text(title, Modifier.testTag("task-title"), style = MaterialTheme.typography.titleMedium)
        if (notes.isNotEmpty()) Text(notes, Modifier.testTag("task-notes"))
        if (step.isNotBlank()) Text(step)
    }
}

@Composable
internal fun DeletedDraft(vm: DayViewModel, message: String, text: String, close: () -> Unit,
                          content: @Composable ColumnScope.() -> Unit) {
    val context = LocalContext.current
    val label = stringResource(R.string.unsaved_draft)
    // Closing implicitly on Back or an outside tap would lose the draft.
    AlertDialog(onDismissRequest = {}, title = { Text(label) }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(message)
            SelectionContainer {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp), content = content)
            }
        }
    }, dismissButton = {
        TextButton(onClick = close) { Text(stringResource(R.string.discard_changes)) }
    }, confirmButton = {
        TextButton(onClick = {
            vm.runAction {
                context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(label, text))
                close()
            }
        }) { Text(stringResource(R.string.copy_draft_and_close)) }
    })
}

@Composable
private fun inlineColors() = TextFieldDefaults.colors(
    focusedContainerColor = Color.Transparent, unfocusedContainerColor = Color.Transparent,
    focusedIndicatorColor = Color.Transparent, unfocusedIndicatorColor = Color.Transparent
)
