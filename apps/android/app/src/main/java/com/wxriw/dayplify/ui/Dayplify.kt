package com.wxriw.dayplify.ui

import android.content.Intent
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.wxriw.dayplify.data.ALL
import com.wxriw.dayplify.data.COMPLETED
import com.wxriw.dayplify.data.INBOX
import com.wxriw.dayplify.data.PLANNED
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.SortOrder
import com.wxriw.dayplify.data.SUGGESTIONS
import com.wxriw.dayplify.data.TODAY
import com.wxriw.dayplify.data.TRASH
import com.wxriw.dayplify.R
import com.wxriw.dayplify.system.ADD_ACTION
import com.wxriw.dayplify.system.OPEN_ACTION
import com.wxriw.dayplify.system.SEARCH_ACTION
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog
import com.wxriw.dayplify.ui.settings.SettingsScreen
import com.wxriw.dayplify.ui.tasks.AddTaskSheet
import com.wxriw.dayplify.ui.tasks.Details
import com.wxriw.dayplify.ui.tasks.HomeScreen
import com.wxriw.dayplify.ui.tasks.ListAction
import com.wxriw.dayplify.ui.tasks.ListDialog
import com.wxriw.dayplify.ui.tasks.NavigationPanel
import com.wxriw.dayplify.ui.tasks.smartViews
import java.io.Serializable
import kotlinx.coroutines.launch

// Save the user's destination while the editor awaits Save, Discard or Cancel.
// A callback would be lost on rotation and could capture an obsolete Activity.
private sealed interface Destination : Serializable {
    data class ListView(val key: String) : Destination
    data class ListEditor(val action: ListAction, val group: String?) : Destination
    data object Settings : Destination
    data class Search(val query: String?) : Destination
    data class Add(val fromShortcut: Boolean = false) : Destination
    data class Task(val id: String?, val fromNotification: Boolean = false) : Destination
}

@Composable
internal fun Dayplify(vm: DayViewModel, data: Snapshot?, bars: (Boolean) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
        Workspace(vm, data, bars, workspaceLayout(maxWidth), maxHeight < 520.dp)
    }
}

@Composable
private fun Workspace(vm: DayViewModel, data: Snapshot?, bars: (Boolean) -> Unit, layout: WorkspaceLayout, short: Boolean) {
    val today by vm.today.collectAsStateWithLifecycle()
    val error by vm.errors.collectAsStateWithLifecycle()
    val workspaceError by vm.repo.workspaceError.collectAsStateWithLifecycle()
    val systemError by vm.repo.systemError.collectAsStateWithLifecycle()
    val snack = remember { SnackbarHostState() }
    val pinned = layout.permanentNavigation
    val drawer = rememberDrawerState(DrawerValue.Closed)
    LaunchedEffect(pinned) {
        if (pinned) drawer.snapTo(DrawerValue.Closed)
    }
    val listState = rememberSaveableStateHolder()
    val scope = rememberCoroutineScope()
    var view by rememberSaveable { mutableStateOf(TODAY) }
    var detail by rememberSaveable { mutableStateOf<String?>(null) }
    var detailVisit by rememberSaveable { mutableIntStateOf(0) }
    var search by rememberSaveable { mutableStateOf<String?>(null) }
    // Shares can arrive while the sheet is open. Keep its original text with
    // the edited title, and give even identical successive shares fresh state.
    var additions by rememberSaveable { mutableStateOf(emptyList<String>()) }
    var sheetId by rememberSaveable { mutableIntStateOf(0) }
    fun finishSheet(id: Int) {
        if (id != sheetId) return
        additions = additions.drop(1)
        sheetId++
    }
    var listDialog by rememberSaveable { mutableStateOf<ListAction?>(null) }
    var dialogGroup by rememberSaveable { mutableStateOf<String?>(null) }
    var settings by rememberSaveable { mutableStateOf(false) }
    var order by rememberSaveable(view) { mutableStateOf(if (view == PLANNED || view == SUGGESTIONS) SortOrder.DUE else SortOrder.NEWEST) }
    // A sync can delete the selected task or its list. Keep its editor
    // mounted so an unsaved draft can be recovered before closing.
    val task = data?.tasks?.firstOrNull { it.id == detail }
    val list = data?.lists?.firstOrNull { it.id == view }
    val onImage = !pinned && view == TODAY && !settings && task == null && search == null && !drawer.isOpen
    var afterClose by rememberSaveable { mutableStateOf<Destination?>(null) }
    fun closeDrawer() {
        if (drawer.isOpen || drawer.targetValue == DrawerValue.Open) scope.launch { drawer.close() }
    }
    fun showView(key: String) {
        view = key
        search = null
        settings = false
    }
    fun show(destination: Destination) {
        when (destination) {
            is Destination.ListView -> {
                showView(destination.key)
                closeDrawer()
            }
            is Destination.ListEditor -> {
                closeDrawer()
                dialogGroup = destination.group
                listDialog = destination.action
            }
            Destination.Settings -> {
                closeDrawer()
                settings = true
            }
            is Destination.Search -> {
                settings = false
                search = destination.query
            }
            is Destination.Add -> {
                if (destination.fromShortcut) showView(TODAY)
                additions += ""
            }
            is Destination.Task -> {
                if (destination.fromNotification) showView(TODAY)
                detail = destination.id
            }
        }
    }
    fun leaveEditor(destination: Destination) {
        if (detail == null) show(destination) else afterClose = destination
    }
    fun closeEditor() {
        val next = afterClose
        // A widget can reopen this same task in the very same frame. Start a
        // fresh editor so a discarded draft or a submitted step cannot return.
        if (next is Destination.Task && next.id == detail) detailVisit++
        afterClose = null
        detail = null
        if (next != null) show(next)
    }
    val dark = isSystemInDarkTheme()
    LaunchedEffect(onImage, dark) { bars(onImage) }
    LaunchedEffect(Unit) { vm.notices.collect { snack.showSnackbar(it) } }
    LaunchedEffect(settings, data?.profile) {
        if (!settings && data != null) vm.microsoft.cancel()
    }
    LaunchedEffect(data, view, detail) {
        if (data != null && list == null && view !in smartViews && view != SUGGESTIONS) view = ALL
        if (data != null && detail != null && task == null) closeEditor()
    }
    val pending = vm.pending.toList()
    LaunchedEffect(pending, data?.owner, listDialog) {
        // The dialog edits the current list. Navigating away would dismiss it
        // and lose its draft. Leave incoming intents queued until it closes.
        if (listDialog != null) return@LaunchedEffect
        if (data == null || data.owner !== vm.repo.data.value?.owner) return@LaunchedEffect
        for (request in pending) {
            if (!vm.pending.remove(request)) continue
            if (request.owner != null && request.owner !== data.owner) continue
            val incoming = request.intent
            val owner = incoming.data?.takeIf { it.isHierarchical && it.scheme == "dayplify" }?.getQueryParameter("profile")
            if (owner != null && owner != data.profile) continue
            when (incoming.action) {
                Intent.ACTION_SEND -> {
                    val text = incoming.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.trim().orEmpty()
                    if (text.isNotBlank()) additions += text
                }
                ADD_ACTION -> if (additions.isEmpty()) leaveEditor(Destination.Add(fromShortcut = true))
                SEARCH_ACTION -> leaveEditor(Destination.Search(""))
                OPEN_ACTION -> {
                    val id = incoming.data?.lastPathSegment?.takeIf { id -> data.active.any { it.id == id } }
                    leaveEditor(Destination.Task(id, fromNotification = true))
                }
            }
        }
    }

    fun navigate(key: String) = leaveEditor(Destination.ListView(key))
    fun showSettings() = leaveEditor(Destination.Settings)
    fun editList(action: ListAction, groupId: String?) {
        // Only list navigation can replace an open task editor.
        when (action) {
            ListAction.NEW_LIST, ListAction.RENAME_LIST, ListAction.DELETE_LIST ->
                leaveEditor(Destination.ListEditor(action, groupId))
            else -> {
                dialogGroup = groupId
                listDialog = action
            }
        }
    }

    // The modal drawer owns Back while open. Leave My Day without a handler for system back-to-home.
    val listBack = remember(view, search != null) { BackPreview() }
    val detailBack = remember(detail) { BackPreview() }
    val settingsBack = remember(settings) { BackPreview() }
    listBack.Handler(enabled = !settings && detail == null && !drawer.isOpen && (search != null || view != TODAY)) {
        if (search != null) search = null else navigate(TODAY)
    }

    val colors = MaterialTheme.colorScheme
    Surface(Modifier.fillMaxSize(), color = if (pinned) colors.surfaceContainerLow else colors.background) {
        if (data == null) {
            Box(contentAlignment = Alignment.Center) { CircularProgressIndicator() }
        } else {
            fun splitFor(key: String, query: String?) = layout.sideBySide && (key != TRASH || query != null)
            val split = splitFor(view, search)
            val navigation: @Composable () -> Unit = {
                listState.SaveableStateProvider("navigation") {
                    NavigationPanel(data, if (settings) null else view, today, vm, ::navigate, ::editList,
                        ::showSettings, layout.navigation, short, drawer)
                }
            }
            @Composable
            fun taskPanes(shownView: String, query: String?, preview: Boolean) {
                val beside = splitFor(shownView, query)
                val tasks: @Composable () -> Unit = {
                    listState.SaveableStateProvider("tasks:$shownView:${query != null}") {
                        HomeScreen(vm, data, shownView, today, list?.takeIf { it.id == shownView }, query,
                            if (shownView == view) order else SortOrder.NEWEST,
                            changeOrder = { order = it }, searchFor = { next ->
                                if (search != null && next != null) search = next
                                else leaveEditor(Destination.Search(next))
                            },
                            openDrawer = if (pinned) null else ({ scope.launch { drawer.open() } }),
                            openSettings = ::showSettings,
                            navigate = ::navigate,
                            add = { if (additions.isEmpty()) leaveEditor(Destination.Add()) },
                            open = { id -> if (id != detail) leaveEditor(Destination.Task(id)) },
                            editList = { action -> editList(action, null) }, snackbar = snack,
                            selectedTask = if (beside && !preview) task?.id else null, compact = short,
                            focusSearch = !preview && !settings && task == null)
                    }
                }
                val layer = if (preview) Modifier.clearAndSetSemantics {} else listBack.pageModifier
                Row(Modifier.fillMaxSize().then(layer)) {
                    Box(Modifier.weight(1f).fillMaxHeight().testTag("task-list")) {
                        if (pinned) {
                            Box(Modifier.fillMaxSize().padding(
                                top = 12.dp, bottom = 12.dp, end = if (beside) 0.dp else 12.dp
                            ).clip(RoundedCornerShape(24.dp))) { tasks() }
                        } else if (preview) {
                            tasks()
                        } else {
                            ModalNavigationDrawer(drawerState = drawer, gesturesEnabled = query == null,
                                drawerContent = { navigation() }) { tasks() }
                        }
                    }
                    if (beside) {
                        Box(Modifier.width(layout.details).fillMaxHeight()) {
                            if (task == null || detailBack.visible) EmptyTaskDetails()
                        }
                    }
                }
            }
            Box(Modifier.fillMaxSize().then(if (pinned) Modifier.systemBarsPadding() else Modifier)) {
                Row(Modifier.fillMaxSize()) {
                    if (pinned) navigation()
                    Box(Modifier.weight(1f).fillMaxHeight().clipToBounds()) {
                        if (listBack.visible) {
                            taskPanes(if (search != null) view else TODAY, null, preview = true)
                        }
                        if ((!settings && (task == null || split)) || detailBack.visible || settingsBack.visible) {
                            taskPanes(view, search, preview = false)
                        }
                        // Keep the editor in a single slot while resizing and previewing its destination.
                        if (!settings && task != null) key(task.id, detailVisit) {
                            val width = if (split) Modifier.width(layout.details) else Modifier.fillMaxWidth()
                            Box(width.fillMaxHeight().align(Alignment.CenterEnd).testTag("detail-pane")
                                .then(detailBack.pageModifier)) {
                                Details(vm, task, data, today, if (split) layout.details else 0.dp, detailBack,
                                    switching = afterClose != null, cancelSwitch = { afterClose = null },
                                    close = ::closeEditor)
                            }
                        }
                        if (settings) {
                            Box(settingsBack.pageModifier.fillMaxSize().background(colors.surfaceContainerLow),
                                contentAlignment = Alignment.TopCenter) {
                                SettingsScreen(vm, data, settingsBack) { settings = false }
                            }
                        }
                    }
                }
                SnackbarHost(snack, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().imePadding().padding(bottom = 12.dp))
            }
            additions.firstOrNull()?.let { initial ->
                val id = sheetId
                key(id) {
                    AddTaskSheet(vm, data, if (search == null) view else INBOX, initial, today,
                        dismiss = { finishSheet(id) },
                        saved = { target ->
                            finishSheet(id)
                            if (view == TRASH || view == COMPLETED || view == SUGGESTIONS || search != null || initial.isNotEmpty()) {
                                navigate(target)
                            }
                        })
                }
            }
            listDialog?.let { action ->
                ListDialog(vm, data, action, list, dialogGroup, close = { listDialog = null }) {
                    listDialog = null
                    navigate(it)
                }
            }
        }
    }

    if (error != null || workspaceError != null || systemError != null) {
        fun dismissError() {
            vm.errors.value = null
            vm.repo.workspaceError.value = null
            vm.repo.systemError.value = null
        }
        PredictiveAlertDialog(
            onDismissRequest = ::dismissError,
            title = {
                Text(stringResource(if (error != null || workspaceError != null) R.string.could_not_complete_the_action
                    else R.string.could_not_update_reminders_or_widgets))
            },
            text = { Text(error ?: workspaceError ?: systemError.orEmpty()) },
            confirmButton = {
                TextButton(onClick = {
                    dismissError()
                    if (data == null) vm.runAction { vm.repo.refresh() }
                }) { Text(stringResource(if (data == null) R.string.retry else R.string.got_it)) }
            }
        )
    }
}
