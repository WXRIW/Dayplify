package com.wxriw.dayplify.ui.tasks

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.automirrored.outlined.*
import androidx.compose.material.icons.filled.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.wxriw.dayplify.data.ALL
import com.wxriw.dayplify.data.COMPLETED
import com.wxriw.dayplify.data.dayChange
import com.wxriw.dayplify.data.IMPORTANT
import com.wxriw.dayplify.data.INBOX
import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.json
import com.wxriw.dayplify.data.PLANNED
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.SortOrder
import com.wxriw.dayplify.data.SUGGESTIONS
import com.wxriw.dayplify.data.TODAY
import com.wxriw.dayplify.data.TRASH
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.components.ChoiceRow
import com.wxriw.dayplify.ui.components.LeadingIcon
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog
import com.wxriw.dayplify.ui.components.PredictiveDropdownMenu
import com.wxriw.dayplify.ui.components.SimpleAction
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.displayDate
import com.wxriw.dayplify.ui.label
import com.wxriw.dayplify.ui.labelRes
import com.wxriw.dayplify.ui.listName
import java.time.LocalDate
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun HomeScreen(vm: DayViewModel, data: Snapshot, view: String, today: LocalDate, list: Item?,
               search: String?, order: SortOrder, changeOrder: (SortOrder) -> Unit, searchFor: (String?) -> Unit,
               openDrawer: (() -> Unit)?, openSettings: () -> Unit, navigate: (String) -> Unit,
               add: () -> Unit, open: (String) -> Unit, editList: (ListAction) -> Unit, snackbar: SnackbarHostState,
               selectedTask: String?, compact: Boolean, focusSearch: Boolean) {
    val context = LocalContext.current
    val colors = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    val rows = remember(data, view, today, search, order) { data.visible(view, today, search, order) }
    val trash = search == null && view == TRASH
    val suggestions = search == null && view == SUGGESTIONS
    val (done, pending) = remember(rows) { rows.partition { it.done } }
    val title = if (suggestions) stringResource(R.string.suggestions) else smartViews[view]?.let { stringResource(it) } ?: list?.title.orEmpty()
    val state = key(view, search != null) { rememberLazyListState() }
    var showDone by rememberSaveable(view) { mutableStateOf(true) }
    var menu by remember { mutableStateOf(false) }
    var sort by remember { mutableStateOf(false) }
    val canAdd = (search == null && view != TRASH && view != COMPLETED && !suggestions)
    val bottomPadding = if (canAdd) 96.dp else 16.dp
    val summary = when {
        view == TODAY -> today.displayDate(context, "MMMMEEEEd")
        trash -> if (rows.isEmpty()) null else stringResource(R.string.restore_items_deleted_in_the_past)
        suggestions -> stringResource(R.string.choose_tasks_to_add_to_my)
        view == COMPLETED -> pluralStringResource(R.plurals.task_count, done.size, done.size)
        else -> pluralStringResource(R.plurals.todo_count, pending.size, pending.size)
    }
    Box(Modifier.fillMaxSize().background(colors.background)) {
        val scenic = view == TODAY && search == null
        val listRadius = if (scenic) 24.dp else 0.dp
        Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal))) {
            if (search != null) {
                TaskSearchField(search, searchFor, focusSearch)
            } else {
                val navIcon: @Composable () -> Unit = {
                    if (suggestions) SimpleAction(stringResource(R.string.back), Icons.AutoMirrored.Outlined.ArrowBack) { navigate(TODAY) }
                    else if (openDrawer != null) SimpleAction(stringResource(R.string.open_lists), Icons.Outlined.Menu, openDrawer)
                }
                val actions: @Composable RowScope.() -> Unit = {
                    if (view == TODAY) SimpleAction(stringResource(R.string.suggestions), Icons.Outlined.Lightbulb) { navigate(SUGGESTIONS) }
                    SimpleAction(stringResource(R.string.search_label), Icons.Outlined.Search) { searchFor("") }
                    Box {
                        SimpleAction(stringResource(R.string.more), Icons.Outlined.MoreVert) { menu = true }
                        PredictiveDropdownMenu(menu, { menu = false }) {
                            if (!trash) DropdownMenuItem(text = { Text(stringResource(R.string.sort)) }, leadingIcon = { Icon(Icons.AutoMirrored.Outlined.Sort, null) },
                                onClick = { menu = false; sort = true })
                            if (list != null) {
                                DropdownMenuItem(text = { Text(stringResource(R.string.rename_list)) },
                                    leadingIcon = { Icon(Icons.Outlined.Edit, null) }, onClick = { menu = false; editList(ListAction.RENAME_LIST) })
                                if (data.groups.isNotEmpty()) {
                                    DropdownMenuItem(text = { Text(stringResource(R.string.move_to_group)) },
                                        leadingIcon = { Icon(Icons.Outlined.Folder, null) }, onClick = { menu = false; editList(ListAction.MOVE_LIST) })
                                }
                                DropdownMenuItem(text = { Text(stringResource(R.string.delete_list), color = colors.error) },
                                    leadingIcon = { Icon(Icons.Outlined.DeleteOutline, null, tint = colors.error) }, onClick = { menu = false; editList(ListAction.DELETE_LIST) })
                            }
                            DropdownMenuItem(text = { Text(stringResource(R.string.settings)) }, leadingIcon = { Icon(Icons.Outlined.Settings, null) },
                                onClick = { menu = false; openSettings() })
                        }
                    }
                }
                val tint = if (scenic) Color.White else colors.onSurface
                val barColors = TopAppBarDefaults.topAppBarColors(
                    containerColor = if (scenic) Color.Transparent else colors.surface,
                    titleContentColor = tint, navigationIconContentColor = tint, actionIconContentColor = tint
                )
                val background = if (scenic) Modifier.myDayBackground(listRadius) else Modifier
                if (compact) TopAppBar(
                    modifier = background,
                    title = { Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                    navigationIcon = navIcon, actions = actions, colors = barColors
                ) else LargeTopAppBar(
                    modifier = background,
                    title = {
                        Column {
                            Text(title, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            if (summary != null) Text(summary, style = MaterialTheme.typography.bodyMedium, maxLines = 2, overflow = TextOverflow.Ellipsis,
                                color = if (scenic) Color.White else colors.onSurfaceVariant)
                        }
                    },
                    expandedHeight = with(LocalDensity.current) {
                        // Leave room under the toolbar for the title and up to two summary lines.
                        val typography = MaterialTheme.typography
                        maxOf(164.dp, 84.dp + typography.headlineMedium.lineHeight.toDp() + typography.bodyMedium.lineHeight.toDp() * 2)
                    }, navigationIcon = navIcon, actions = actions, colors = barColors
                )
            }
            Surface(Modifier.fillMaxSize(), shape = RoundedCornerShape(
                topStart = listRadius, topEnd = listRadius
            ), color = colors.surface) {
                if (rows.isEmpty()) {
                    val (heading, hint) = when {
                        search != null -> stringResource(R.string.no_tasks_found) to stringResource(R.string.try_another_search)
                        trash -> stringResource(R.string.no_recently_deleted_items) to stringResource(R.string.deleted_tasks_and_lists_are_kept)
                        suggestions -> null to stringResource(R.string.no_suggestions)
                        view == TODAY -> stringResource(R.string.focus_on_your_day) to stringResource(R.string.get_things_done_with_my_day)
                        view == IMPORTANT -> stringResource(R.string.important_tasks) to stringResource(R.string.star_tasks_to_see_them_here)
                        view == PLANNED -> stringResource(R.string.planned_tasks) to stringResource(R.string.tasks_with_due_dates_or_reminders)
                        view == ALL -> stringResource(R.string.all_tasks_title) to stringResource(R.string.all_tasks_hint)
                        view == COMPLETED -> stringResource(R.string.completed_tasks) to stringResource(R.string.all_your_completed_tasks_show_up)
                        view == INBOX -> stringResource(R.string.unsorted_tasks) to stringResource(R.string.unsorted_tasks_hint)
                        else -> stringResource(R.string.this_list_is_empty) to stringResource(R.string.add_your_first_task)
                    }
                    Column(Modifier.fillMaxSize().navigationBarsPadding().imePadding().verticalScroll(rememberScrollState())
                        .padding(start = 24.dp, end = 24.dp, top = 16.dp, bottom = bottomPadding),
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                        Image(painterResource(R.drawable.notebook), null, Modifier.width(if (compact) 94.dp else 184.dp).aspectRatio(1.44f))
                        Spacer(Modifier.height(16.dp))
                        if (heading != null) Text(heading, style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.SemiBold, textAlign = TextAlign.Center)
                        Text(hint, Modifier.widthIn(max = 360.dp).padding(top = 8.dp), style = MaterialTheme.typography.bodyMedium,
                            color = colors.onSurfaceVariant, textAlign = TextAlign.Center)
                        if (view == TODAY && search == null && data.active.any { !it.done }) {
                            TextButton(onClick = { navigate(SUGGESTIONS) }, Modifier.padding(top = 8.dp)) { Text(stringResource(R.string.see_suggestions)) }
                        }
                    }
                } else {
                    val addedMessage = stringResource(R.string.added_to_my_day)
                    LazyColumn(Modifier.fillMaxSize().navigationBarsPadding().imePadding(), state,
                        contentPadding = PaddingValues(top = 8.dp, bottom = bottomPadding)) {
                        if (trash) {
                            items(rows, key = { it.id }) { row ->
                                val isList = row in data.allLists
                                val parent = data.deletedParent(row)
                                ListItem(
                                    shapes = ListItemDefaults.shapes(shape = RoundedCornerShape(14.dp)),
                                    supportingContent = { Text(when {
                                        isList -> stringResource(R.string.list)
                                        parent != null -> stringResource(R.string.restore_list_first, parent.title)
                                        else -> data.listName(context, row.list)
                                    }) },
                                    leadingContent = { LeadingIcon(if (isList) Icons.AutoMirrored.Outlined.List else Icons.Outlined.DeleteOutline, row.listIcon?.emoji) },
                                    trailingContent = {
                                        TextButton(enabled = parent == null, onClick = {
                                            vm.edit(data.owner, row, json("deleted" to false), if (isList) "list" else "task")
                                        }) { Text(stringResource(R.string.restore)) }
                                    }
                                ) {
                                    Text(row.listIcon?.label ?: row.title)
                                }
                            }
                        } else {
                            fun LazyListScope.tasks(items: List<Item>) {
                                items(items, key = { it.id }) { row ->
                                    TaskRow(row, data, today, suggestions, search != null || view != data.listKey(row),
                                        modifier = Modifier.animateItem(), highlighted = row.id == selectedTask,
                                        open = { open(row.id) },
                                        toggle = { vm.edit(data.owner, row, json("done" to !row.done)) },
                                        star = { vm.edit(data.owner, row, json("star" to !row.star)) },
                                        pick = { vm.edit(data.owner, row, dayChange(true, today)) {
                                            scope.launch { snackbar.showSnackbar(addedMessage) }
                                        } })
                                }
                            }
                            tasks(pending)
                            if (done.isNotEmpty() && (view != COMPLETED || search != null)) {
                                item(key = "completed-heading") {
                                    TextButton(onClick = { showDone = !showDone }, modifier = Modifier.padding(horizontal = 16.dp),
                                        contentPadding = PaddingValues(end = 16.dp)) {
                                        Box(Modifier.width(48.dp), contentAlignment = Alignment.Center) {
                                            Icon(if (showDone) Icons.Outlined.ExpandMore else Icons.Outlined.ChevronRight, null)
                                        }
                                        Spacer(Modifier.width(16.dp))
                                        Text(stringResource(R.string.completed_count, done.size), fontWeight = FontWeight.Medium)
                                    }
                                }
                            }
                            if (showDone || (view == COMPLETED && search == null)) tasks(done)
                        }
                    }
                }
            }
        }
        if (canAdd) ExtendedFloatingActionButton(
            onClick = add, text = { Text(stringResource(R.string.add_task), fontWeight = FontWeight.Medium, fontSize = 16.sp) },
            icon = { Icon(Icons.Outlined.Add, null) },
            containerColor = if (vm.appColors.dynamic) colors.primaryContainer else colors.primary,
            contentColor = if (vm.appColors.dynamic) colors.onPrimaryContainer else colors.onPrimary,
            modifier = Modifier.testTag("quick-add").align(Alignment.BottomEnd)
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)).padding(16.dp)
        )
    }
    if (sort) SortDialog(order, changeOrder) { sort = false }
}

// The app bar has already applied any remaining system insets. Keep the lighthouse
// (three quarters across, halfway down the photo) in the visible part of that bar.
internal fun myDayPhotoBounds(bar: Size, photo: Size, radius: Float): Rect {
    val bottom = bar.height + radius
    val scaled = photo * maxOf(bar.width / photo.width, bottom / photo.height)
    val left = (bar.width - scaled.width) * 0.75f
    val top = maxOf((bar.height - scaled.height) / 2, bottom - scaled.height)
    return Rect(Offset(left, top), scaled)
}

@Composable
private fun Modifier.myDayBackground(listRadius: Dp): Modifier {
    val photo = painterResource(R.drawable.my_day_cape)
    val dark = isSystemInDarkTheme()
    return drawWithCache {
        val radius = listRadius.toPx()
        val bounds = myDayPhotoBounds(size, photo.intrinsicSize, radius)
        // Paint through the list's rounded corners without adding space to the bar.
        val coverage = Size(size.width, size.height + radius)
        val shade = Brush.horizontalGradient(
            0f to Color(0x56102B54), 0.40f to Color(0x40112C51), 0.68f to Color.Transparent
        )
        onDrawBehind {
            clipRect(bottom = coverage.height) {
                translate(bounds.left, bounds.top) { with(photo) { draw(bounds.size) } }
                drawRect(shade, size = coverage)
                if (dark) drawRect(Color(0x35111C3D), size = coverage)
            }
        }
    }
}

@Composable
private fun TaskSearchField(query: String, searchFor: (String?) -> Unit, focusSearch: Boolean) {
    val focus = remember { FocusRequester() }
    val focusManager = LocalFocusManager.current
    val label = stringResource(R.string.search_label)
    val colors = SearchBarDefaults.colors()
    // Results stay in the task list. A collapsed Material SearchBar disables the soft keyboard.
    Surface(
        modifier = Modifier.statusBarsPadding().padding(horizontal = 16.dp, vertical = 12.dp).fillMaxWidth(),
        shape = SearchBarDefaults.dockedShape,
        color = colors.containerColor
    ) {
        BoxWithConstraints {
            // Leave room for the 48 dp back button and field padding. An empty
            // field has no clear button, even on the narrowest task pane.
            val hintWidth = with(LocalDensity.current) { (maxWidth - 80.dp).roundToPx() }
            TextField(
                value = query,
                onValueChange = searchFor,
                modifier = Modifier.fillMaxWidth().heightIn(min = SearchBarDefaults.InputFieldHeight)
                    .focusRequester(focus).semantics { contentDescription = label },
                singleLine = true,
                colors = colors.inputFieldColors.copy(
                    focusedIndicatorColor = Color.Transparent,
                    unfocusedIndicatorColor = Color.Transparent
                ),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { focusManager.clearFocus() }),
                placeholder = {
                    val full = stringResource(R.string.search_tasks_steps_and_notes)
                    val measured = rememberTextMeasurer().measure(full, style = LocalTextStyle.current, softWrap = false)
                    Text(if (measured.size.width <= hintWidth) full else stringResource(R.string.search),
                        maxLines = 1, overflow = TextOverflow.Ellipsis)
                },
                leadingIcon = {
                    Box(Modifier.offset(x = 4.dp)) {
                        SimpleAction(stringResource(R.string.back), Icons.AutoMirrored.Outlined.ArrowBack) { searchFor(null) }
                    }
                },
                trailingIcon = if (query.isNotEmpty()) ({
                    Box(Modifier.offset(x = (-4).dp)) {
                        SimpleAction(stringResource(R.string.clear), Icons.Outlined.Close) { searchFor("") }
                    }
                }) else null
            )
        }
    }
    // A search list revealed behind another page must not summon the keyboard.
    LaunchedEffect(Unit) { if (focusSearch) focus.requestFocus() }
}

@Composable
private fun SortDialog(order: SortOrder, changeOrder: (SortOrder) -> Unit, dismiss: () -> Unit) {
    PredictiveAlertDialog(onDismissRequest = dismiss, title = { Text(stringResource(R.string.sort_by)) }, text = {
        Column(Modifier.verticalScroll(rememberScrollState()).selectableGroup()) {
            SortOrder.entries.forEach { entry ->
                ChoiceRow(stringResource(entry.labelRes), entry == order) { changeOrder(entry); dismiss() }
            }
        }
    }, confirmButton = { TextButton(onClick = dismiss) { Text(stringResource(R.string.cancel)) } })
}

@Composable
fun DoneButton(item: Item, modifier: Modifier = Modifier, click: () -> Unit) {
    IconToggleButton(checked = item.done, onCheckedChange = { click() }, modifier = modifier) {
        Icon(if (item.done) Icons.Filled.CheckCircle else Icons.Outlined.RadioButtonUnchecked,
            if (item.done) stringResource(R.string.mark_as_incomplete) else stringResource(R.string.task_step_done),
            tint = if (item.done) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

@Composable
fun StarButton(checked: Boolean, enabled: Boolean = true, click: () -> Unit) {
    IconToggleButton(checked = checked, enabled = enabled, onCheckedChange = { click() }) {
        Icon(if (checked) Icons.Filled.Star else Icons.Outlined.StarBorder, if (checked) stringResource(R.string.remove_importance) else stringResource(R.string.mark_as_important),
            tint = if (checked) Color(0xFFE99B1B) else MaterialTheme.colorScheme.onSurfaceVariant)
    }
}

// A 2 dp circle with 4 dp of space on either side. Draw only in the gap.
private val hintGap = 10.dp

@Composable
internal fun TaskMetadata(listName: String?, progress: String?, due: String?, overdue: Boolean,
                          icons: List<Pair<Int, ImageVector>>, tint: Color) {
    val hint = Modifier.drawBehind {
        val halfGap = hintGap.toPx() / 2
        val x = if (layoutDirection == LayoutDirection.Ltr) -halfGap else size.width + halfGap
        drawCircle(tint, 1.dp.toPx(), Offset(x, size.height / 2))
    }
    val style = MaterialTheme.typography.bodySmall
    // FlowRow clips the leading dot on every line, including after a font-size change.
    FlowRow(Modifier.padding(top = 3.dp).clipToBounds(), horizontalArrangement = Arrangement.spacedBy(hintGap),
        verticalArrangement = Arrangement.spacedBy(4.dp), itemVerticalAlignment = Alignment.CenterVertically) {
        if (listName != null) Text(listName, hint, color = tint, style = style,
            maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (progress != null) Text(progress, hint, color = tint, style = style,
            maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (due != null) {
            val description = stringResource(R.string.due_on, due)
            val color = if (overdue) MaterialTheme.colorScheme.error else tint
            Row(hint.clearAndSetSemantics { contentDescription = description },
                horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Outlined.CalendarToday, null, Modifier.size(16.dp), color)
                Text(due, color = color, style = style, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        if (icons.isNotEmpty()) Row(hint, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for ((label, icon) in icons) Icon(icon, stringResource(label), Modifier.size(16.dp), tint)
        }
    }
}

@Composable
private fun TaskRow(item: Item, data: Snapshot, today: LocalDate, suggestions: Boolean, showList: Boolean,
                    modifier: Modifier, highlighted: Boolean, open: () -> Unit,
                    toggle: () -> Unit, star: () -> Unit, pick: () -> Unit) {
    val context = LocalContext.current
    val colors = MaterialTheme.colorScheme
    val listName = if (showList) data.listName(context, item.list) else null
    val due = item.due?.label(context, today)
    val overdue = !item.done && item.due?.isBefore(today) == true
    val steps = item.steps
    val progress = if (steps.isEmpty()) null else
        stringResource(R.string.step_progress, steps.count { it.done }, steps.size)
    val hasText = listName != null || due != null || progress != null
    val icons = buildList {
        if (item.reminder != null) add(R.string.has_a_reminder to Icons.Outlined.NotificationsNone)
        if (item.files.isNotEmpty()) add(R.string.has_attachments to Icons.Outlined.AttachFile)
        if (item.notes.isNotBlank()) add(R.string.has_notes to Icons.AutoMirrored.Outlined.Notes)
    }
    ListItem(
        modifier = modifier.clickable(onClick = open).semantics { if (highlighted) selected = true },
        // Material switches to top alignment when a subtitle wraps. Both actions
        // should stay centered on the full row regardless of the text height.
        verticalAlignment = Alignment.CenterVertically,
        shapes = ListItemDefaults.shapes(shape = RectangleShape),
        colors = ListItemDefaults.colors(containerColor = if (highlighted) colors.primaryContainer else colors.surface),
        supportingContent = if (hasText || icons.isNotEmpty()) ({
            val tint = if (highlighted) colors.onPrimaryContainer else colors.onSurfaceVariant
            TaskMetadata(listName, progress, due, overdue, icons, tint)
        }) else null,
        // ListItem supplies 12 dp of spacing. Match the 48 dp control and
        // 16 dp gap in the completed header and task editor.
        leadingContent = { DoneButton(item, Modifier.padding(end = 4.dp).size(48.dp), toggle) },
        trailingContent = {
            Box(Modifier.size(48.dp), propagateMinConstraints = true) {
                if (suggestions) SimpleAction(stringResource(R.string.add_to_my_day), Icons.Outlined.Add, pick)
                else StarButton(item.star, click = star)
            }
        }
    ) {
        Text(item.title, maxLines = 3, overflow = TextOverflow.Ellipsis,
            textDecoration = if (item.done) TextDecoration.LineThrough else TextDecoration.None,
            color = when {
                highlighted -> colors.onPrimaryContainer
                item.done -> colors.onSurfaceVariant
                else -> colors.onSurface
            })
    }
}
