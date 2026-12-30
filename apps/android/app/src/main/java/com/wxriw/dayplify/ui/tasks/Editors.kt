package com.wxriw.dayplify.ui.tasks

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.automirrored.outlined.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.wxriw.dayplify.data.ALL
import com.wxriw.dayplify.data.IMPORTANT
import com.wxriw.dayplify.data.INBOX
import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.json
import com.wxriw.dayplify.data.newTask
import com.wxriw.dayplify.data.PLANNED
import com.wxriw.dayplify.data.SHARED_TITLE_LIMIT
import com.wxriw.dayplify.data.sharedTitle
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.text
import com.wxriw.dayplify.data.TODAY
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.BackPreview
import com.wxriw.dayplify.ui.components.ChoiceRow
import com.wxriw.dayplify.ui.components.LeadingIcon
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog
import com.wxriw.dayplify.ui.components.SimpleAction
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.label
import com.wxriw.dayplify.ui.listName
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZonedDateTime
import kotlinx.coroutines.delay

// A refreshed snapshot may reach a dialog before it commits. Observe only
// its own field so unrelated changes can still be saved independently.
@Composable
internal fun changedSinceOpen(item: Item?, field: String, id: String? = item?.id): Boolean {
    val revision = item?.heads?.text(field)
    val original by rememberSaveable(id, field) { mutableStateOf(revision) }
    return original != revision
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DateDialog(initial: LocalDate?, dismiss: () -> Unit, selected: (LocalDate) -> Unit) {
    // Material's date picker represents calendar dates at UTC midnight.
    // Imported dates can be outside Material's default 1900–2100 range.
    val date = initial?.takeIf { it.year in 1..9999 } ?: LocalDate.now()
    val state = rememberDatePickerState(
        initialSelectedDateMillis = date.toEpochDay() * 86_400_000L,
        yearRange = minOf(1900, date.year)..maxOf(2100, date.year)
    )
    val back = remember { BackPreview() }
    DatePickerDialog(onDismissRequest = dismiss, modifier = back.overlayModifier, confirmButton = {
        back.Handler(onBack = dismiss)
        TextButton(enabled = state.selectedDateMillis != null, onClick = {
            state.selectedDateMillis?.let { selected(LocalDate.ofEpochDay(Math.floorDiv(it, 86_400_000L))) }
        }) { Text(stringResource(R.string.ok)) }
    }, dismissButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } }) {
        DatePicker(state)
    }
}

internal fun ZonedDateTime.reminderAt(day: LocalDate, hour: Int, minute: Int): Instant? {
    // The picker only displays minutes. Confirming without edits must keep
    // imported seconds and the original occurrence of a repeated local hour.
    if (day == toLocalDate() && hour == this.hour && minute == this.minute) return toInstant()
    val local = day.atTime(hour, minute)
    if (zone.rules.getValidOffsets(local).isEmpty()) return null
    return ZonedDateTime.ofLocal(local, zone, offset).toInstant()
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReminderDialog(initial: Instant?, dismiss: () -> Unit, selected: (Instant) -> Unit) {
    val context = LocalContext.current
    val at = rememberSaveable {
        initial?.atZone(ZoneId.systemDefault()) ?: ZonedDateTime.now().plusHours(1).withSecond(0).withNano(0)
    }
    var day by rememberSaveable { mutableStateOf(at.toLocalDate()) }
    var choosingTime by rememberSaveable { mutableStateOf(false) }
    val state = rememberTimePickerState(initialHour = at.hour, initialMinute = at.minute, is24Hour = android.text.format.DateFormat.is24HourFormat(context))
    var keyboard by rememberSaveable { mutableStateOf(false) }
    if (!choosingTime) {
        DateDialog(day, dismiss) { day = it; choosingTime = true }
    } else {
        val reminder = at.reminderAt(day, state.hour, state.minute)
        PredictiveAlertDialog(onDismissRequest = dismiss,
            title = { Text(stringResource(R.string.choose_a_reminder_time)) },
            text = {
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), horizontalAlignment = Alignment.CenterHorizontally) {
                    if (keyboard) TimeInput(state) else BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                        val layout = if (maxWidth >= 504.dp) TimePickerLayoutType.Horizontal else TimePickerLayoutType.Vertical
                        TimePicker(state, layoutType = layout)
                    }
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        SimpleAction(if (keyboard) stringResource(R.string.switch_to_clock) else stringResource(R.string.switch_to_keyboard),
                            if (keyboard) Icons.Outlined.Schedule else Icons.Outlined.Keyboard) { keyboard = !keyboard }
                        TextButton(onClick = { choosingTime = false }) { Text(day.label(context)) }
                    }
                    if (reminder == null) {
                        Text(stringResource(R.string.invalid_local_time), color = MaterialTheme.colorScheme.error)
                    }
                }
            },
            confirmButton = {
                TextButton(enabled = reminder != null, onClick = { reminder?.let(selected) }) {
                    Text(stringResource(R.string.ok))
                }
            },
            dismissButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } }
        )
    }
}

@Composable
fun ListPicker(data: Snapshot, current: String, dismiss: () -> Unit, selected: (String) -> Unit) {
    val context = LocalContext.current
    PredictiveAlertDialog(onDismissRequest = dismiss, title = { Text(stringResource(R.string.choose_a_list)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()).selectableGroup()) {
                (listOf(INBOX) + data.lists.map { it.id }).forEach { id ->
                    ChoiceRow(data.listName(context, id), id == current) { selected(id) }
                }
            }
        }, confirmButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } })
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun AddTaskSheet(vm: DayViewModel, data: Snapshot, view: String, initial: String, today: LocalDate,
                 dismiss: () -> Unit, saved: (String) -> Unit) {
    val context = LocalContext.current
    var calendar by rememberSaveable { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    var title by rememberSaveable { mutableStateOf(sharedTitle(initial)) }
    var star by rememberSaveable { mutableStateOf(view == IMPORTANT) }
    var dayChoice by rememberSaveable { mutableStateOf<Boolean?>(if (view == TODAY) true else null) }
    var due by rememberSaveable { mutableStateOf(if (view == PLANNED) today else null) }
    val day = dayChoice ?: (due == today)
    var list by rememberSaveable { mutableStateOf(data.lists.firstOrNull { it.id == view }?.id ?: INBOX) }
    val invalidListMessage = stringResource(R.string.choose_a_list_again)
    var picking by rememberSaveable { mutableStateOf(false) }
    val draft = vm.taskCreation.rememberDraft(vm, data.owner, saved)
    val busy = vm.taskCreation.busy(draft)
    fun save() {
        if (title.isBlank() || busy) return
        val target = list
        vm.runAction {
            vm.taskCreation.submit(draft) {
                check(target == INBOX || data.lists.any { it.id == target }) { invalidListMessage }
                val changes = newTask(title, target, due, today, dayChoice, star)
                if (initial.length > SHARED_TITLE_LIMIT) changes.put("notes", initial)
                vm.repo.edit(data.owner, null, changes)
                target
            }
        }
    }
    ModalBottomSheet(onDismissRequest = { if (!busy) dismiss() },
        sheetGesturesEnabled = !busy,
        properties = ModalBottomSheetProperties(shouldDismissOnBackPress = !busy, shouldDismissOnClickOutside = !busy),
        sheetState = rememberBottomSheetState(
            initialValue = SheetValue.Hidden,
            enabledValues = setOf(SheetValue.Hidden, SheetValue.Expanded)
        ),
        containerColor = MaterialTheme.colorScheme.surface) {
        Column(Modifier.imePadding().padding(start = 16.dp, end = 16.dp, bottom = 16.dp)) {
            // Reserve the action row above the keyboard. Only the fields scroll
            // when the sheet is short or a shared title takes several lines.
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
                Row(Modifier.fillMaxWidth().padding(bottom = 8.dp), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween) {
                    TextButton(onClick = { picking = true }, Modifier.weight(1f, fill = false), enabled = !busy) {
                        val icon = data.listIcon(list)
                        LeadingIcon(Icons.AutoMirrored.Outlined.List, icon?.emoji)
                        Spacer(Modifier.width(8.dp))
                        Text(icon?.label ?: data.listName(context, list), maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
                        Icon(Icons.Outlined.ArrowDropDown, null)
                    }
                    StarButton(star, enabled = !busy) { star = !star }
                }
                OutlinedTextField(title, { title = it }, Modifier.fillMaxWidth().focusRequester(focus),
                    placeholder = { Text(stringResource(if (view == PLANNED && due == today) R.string.add_task_due_today else R.string.add_task)) },
                    maxLines = 4, readOnly = busy,
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { save() }))
            }
            Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    FilterChip(day, { dayChoice = !day }, label = { Text(stringResource(R.string.today)) }, enabled = !busy,
                        leadingIcon = { Icon(Icons.Outlined.WbSunny, null, Modifier.size(FilterChipDefaults.IconSize)) })
                    InputChip(selected = due != null, onClick = { calendar = true }, enabled = !busy,
                        label = { Text(due?.label(context, today) ?: stringResource(R.string.due_date)) },
                        leadingIcon = { Icon(Icons.Outlined.CalendarToday, null, Modifier.size(InputChipDefaults.IconSize)) },
                        trailingIcon = if (due != null) ({ Icon(Icons.Outlined.Close, stringResource(R.string.remove_date), Modifier.size(InputChipDefaults.IconSize).clickable(enabled = !busy) { due = null }) }) else null)
                }
                FilledIconButton(onClick = { save() }, enabled = title.isNotBlank() && !busy, modifier = Modifier.padding(start = 8.dp)) {
                    Icon(Icons.Outlined.ArrowUpward, stringResource(R.string.save_task))
                }
            }
        }
        LaunchedEffect(Unit) { delay(180); focus.requestFocus() }
    }
    if (calendar) DateDialog(due, { calendar = false }) { due = it; calendar = false }
    if (picking) ListPicker(data, list, { picking = false }) { list = it; picking = false }
}

enum class ListAction(val label: Int) {
    NEW_LIST(R.string.new_list), RENAME_LIST(R.string.rename_list), DELETE_LIST(R.string.delete_list_label),
    MOVE_LIST(R.string.move_to_group), NEW_GROUP(R.string.new_group), RENAME_GROUP(R.string.rename_group),
    UNGROUP(R.string.ungroup)
}

@Composable
fun ListDialog(vm: DayViewModel, data: Snapshot, action: ListAction, list: Item?, groupId: String?,
               close: () -> Unit, saved: (String) -> Unit) {
    val creating = action == ListAction.NEW_LIST || action == ListAction.NEW_GROUP
    val deleting = action == ListAction.DELETE_LIST || action == ListAction.UNGROUP
    val group = action == ListAction.NEW_GROUP || action == ListAction.RENAME_GROUP || action == ListAction.UNGROUP
    // Deleting the selected list switches the board to All. Keep the rename
    // tied to its original item and revision, even if that item returns.
    val target by rememberSaveable { mutableStateOf(if (group) groupId else list?.id) }
    val item = when {
        creating -> null
        group -> data.groups.firstOrNull { it.id == target }
        else -> data.lists.firstOrNull { it.id == target }
    }
    if (action == ListAction.MOVE_LIST) {
        if (item == null) LaunchedEffect(Unit) { close() }
        else MoveListDialog(vm, data, item, close)
        return
    }
    val original by rememberSaveable { mutableStateOf(item?.title.orEmpty()) }
    var title by rememberSaveable { mutableStateOf(original) }
    val renamed = changedSinceOpen(item, "title", target)
    // A single refresh can deliver both deletion and restoration without
    // ever removing this item from the visible list.
    val restored = deleting && changedSinceOpen(item, "deleted", target)
    val available by rememberUpdatedState(creating || item != null)
    if (!available) {
        if (deleting || title == original || title.isBlank()) LaunchedEffect(Unit) { close() }
        else {
            val message = stringResource(if (group) R.string.ungrouped_draft else R.string.deleted_list_draft)
            DeletedDraft(vm, message, title, close) { Text(title, style = MaterialTheme.typography.titleMedium) }
        }
        return
    }
    val conflict = stringResource(when {
        restored -> R.string.item_restored
        deleting -> if (group) R.string.group_renamed else R.string.list_renamed
        group -> R.string.group_changed_while_editing
        else -> R.string.list_changed_while_editing
    })
    val focus = remember { FocusRequester() }
    val draft = vm.listEdit.rememberDraft(vm, data.owner) { id ->
        if (group) close() else saved(if (deleting) ALL else id)
    }
    val busy = vm.listEdit.busy(draft)
    fun save() {
        if (!available || busy || title.isBlank() && !deleting) return
        if (!creating && !deleting && title == item?.title) return close()
        if (restored || renamed && (deleting || title.trim() != item?.title)) {
            if (restored) close()
            vm.errors.value = conflict
            return
        }
        vm.runAction {
            vm.listEdit.submit(draft) {
                val change = if (deleting) json("deleted" to true) else json("title" to title.trim())
                if (action == ListAction.NEW_LIST && groupId != null) change.put("group", groupId)
                vm.repo.edit(data.owner, item, change, if (group) "group" else "list")
            }
        }
    }
    PredictiveAlertDialog(onDismissRequest = close, dismissEnabled = !busy,
        title = { Text(stringResource(when {
            action == ListAction.UNGROUP -> R.string.ungroup_question
            action == ListAction.NEW_LIST && groupId != null -> R.string.new_list_in_group
            else -> action.label
        })) },
        text = {
            if (deleting) Text(stringResource(if (group) R.string.ungroup_message else R.string.delete_list_message, title),
                Modifier.verticalScroll(rememberScrollState()))
            else {
                OutlinedTextField(title, { if (available) title = it }, Modifier.fillMaxWidth().focusRequester(focus),
                    label = { Text(stringResource(if (group) R.string.group_name else R.string.list_name)) },
                    singleLine = true, readOnly = busy, keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { save() }))
                LaunchedEffect(Unit) { focus.requestFocus() }
            }
        },
        dismissButton = { TextButton(enabled = !busy, onClick = close) { Text(stringResource(R.string.cancel)) } },
        confirmButton = {
            TextButton(enabled = !busy && (deleting || title.isNotBlank()), onClick = { save() }) {
                when {
                    action == ListAction.UNGROUP -> Text(stringResource(R.string.ungroup))
                    deleting -> Text(stringResource(R.string.delete), color = MaterialTheme.colorScheme.error)
                    else -> Text(stringResource(if (creating) R.string.create else R.string.save))
                }
            }
        })
}

@Composable
private fun MoveListDialog(vm: DayViewModel, data: Snapshot, list: Item, close: () -> Unit) {
    val current = data.groupOf(list)
    val moved = changedSinceOpen(list, "group")
    val conflict = stringResource(R.string.list_moved_while_editing)
    val draft = vm.listEdit.rememberDraft(vm, data.owner) { close() }
    val busy = vm.listEdit.busy(draft)
    fun move(destination: Item?) {
        if (busy) return
        if (destination == current) return close()
        if (moved) {
            vm.errors.value = conflict
            return
        }
        vm.runAction {
            vm.listEdit.submit(draft) {
                vm.repo.edit(data.owner, list, json("group" to destination?.id), "list")
            }
        }
    }
    PredictiveAlertDialog(onDismissRequest = close, dismissEnabled = !busy,
        title = { Text(stringResource(R.string.move_to_group)) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()).selectableGroup()) {
                (listOf(null) + data.groups).forEach { group ->
                    ChoiceRow(group?.title ?: stringResource(R.string.no_group), current == group, enabled = !busy) { move(group) }
                }
            }
        }, confirmButton = { TextButton(enabled = !busy, onClick = close) { Text(stringResource(R.string.cancel)) } })
}
