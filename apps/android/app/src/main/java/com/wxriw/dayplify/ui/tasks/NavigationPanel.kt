package com.wxriw.dayplify.ui.tasks

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.automirrored.outlined.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.wxriw.dayplify.data.ALL
import com.wxriw.dayplify.data.COMPLETED
import com.wxriw.dayplify.data.IMPORTANT
import com.wxriw.dayplify.data.INBOX
import com.wxriw.dayplify.data.Item
import com.wxriw.dayplify.data.ListIcon
import com.wxriw.dayplify.data.PLANNED
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.data.TODAY
import com.wxriw.dayplify.data.TRASH
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.components.LeadingIcon
import com.wxriw.dayplify.ui.components.PredictiveDropdownMenu
import com.wxriw.dayplify.ui.components.SimpleAction
import com.wxriw.dayplify.ui.DayViewModel
import com.wxriw.dayplify.ui.syncSummary
import java.time.LocalDate

val smartViews = linkedMapOf(
    TODAY to R.string.today, IMPORTANT to R.string.important, PLANNED to R.string.planned, ALL to R.string.all_tasks,
    COMPLETED to R.string.completed_label, INBOX to R.string.inbox, TRASH to R.string.recently_deleted
)

private fun viewIcon(view: String): ImageVector = when (view) {
    TODAY -> Icons.Outlined.WbSunny
    IMPORTANT -> Icons.Outlined.StarBorder
    PLANNED -> Icons.Outlined.CalendarToday
    ALL -> Icons.Outlined.Layers
    COMPLETED -> Icons.Outlined.CheckCircle
    INBOX -> Icons.Outlined.Home
    TRASH -> Icons.Outlined.DeleteOutline
    else -> Icons.AutoMirrored.Outlined.List
}

@Composable
fun NavigationPanel(data: Snapshot, view: String?, today: LocalDate, vm: DayViewModel,
                    navigate: (String) -> Unit, editList: (ListAction, String?) -> Unit, settings: () -> Unit,
                    width: Dp, short: Boolean, drawerState: DrawerState) {
    val syncing by vm.repo.syncing.collectAsStateWithLifecycle()
    val failure by vm.repo.syncError.collectAsStateWithLifecycle()
    val lastSync by vm.repo.lastSync.collectAsStateWithLifecycle()
    val colors = MaterialTheme.colorScheme
    val pinned = width > 0.dp
    val slim = pinned && width < 260.dp
    val background = if (pinned) colors.surfaceContainerLow else colors.surface
    val itemHeight = if (pinned) 48.dp else 52.dp
    val largeText = LocalDensity.current.fontScale > 1f
    val itemInset = if (slim) 6.dp else 12.dp
    val sectionInset = itemInset + 16.dp // Align the heading and dividers with the leading icon slot.
    val itemModifier = Modifier.padding(horizontal = itemInset)
        .then(if (largeText) Modifier.heightIn(min = itemHeight) else Modifier.height(itemHeight))
    val nestedItem = itemModifier.padding(start = if (slim) 16.dp else 24.dp)
    val labelSize = if (slim) 14.sp else 16.sp
    var collapsed by rememberSaveable(data.profile) { mutableStateOf(emptyList<String>()) }
    val selectedGroup = data.lists.firstOrNull { it.id == view }?.let { data.groupOf(it)?.id }
    LaunchedEffect(view, selectedGroup) {
        if (selectedGroup != null && selectedGroup in collapsed) collapsed = collapsed - selectedGroup
    }
    @Composable fun nav(key: String, name: String, listIcon: ListIcon? = null, nested: Boolean = false) {
        val count = remember(data, today, key) {
            if (key == INBOX || key !in smartViews) data.openCounts[key] ?: 0
            else data.visible(key, today).count { key == COMPLETED || key == TRASH || !it.done }
        }
        val tint = when (key) {
            TODAY -> Color(0xFFD38B1F)
            IMPORTANT -> Color(0xFFDE6171)
            PLANNED -> Color(0xFF29947D)
            COMPLETED -> Color(0xFF64849D)
            TRASH -> colors.onSurfaceVariant
            else -> colors.primary
        }
        NavigationDrawerItem(
            label = { Text(listIcon?.label ?: name, maxLines = if (slim) 2 else 1, overflow = TextOverflow.Ellipsis,
                fontSize = labelSize) },
            icon = { LeadingIcon(viewIcon(key), listIcon?.emoji, tint) },
            selected = view == key, onClick = { navigate(key) },
            badge = if (count > 0) ({ Text("$count", color = colors.onSurfaceVariant) }) else null,
            modifier = if (nested) nestedItem else itemModifier,
            colors = NavigationDrawerItemDefaults.colors(selectedContainerColor = colors.primaryContainer,
                unselectedContainerColor = background)
        )
    }
    @Composable fun newList(modifier: Modifier, group: String? = null) {
        NavigationDrawerItem(
            label = { Text(stringResource(if (group == null) R.string.new_list else R.string.new_list_in_group),
                fontSize = labelSize) },
            icon = { Icon(Icons.Outlined.Add, null) },
            selected = false, onClick = { editList(ListAction.NEW_LIST, group) },
            modifier = modifier,
            colors = NavigationDrawerItemDefaults.colors(unselectedContainerColor = background,
                unselectedIconColor = colors.primary, unselectedTextColor = colors.primary)
        )
    }
    val accountHeader: @Composable () -> Unit = {
        Row(Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = settings)
            .padding(start = if (slim) 12.dp else 24.dp, end = if (slim) 4.dp else 12.dp)
            .padding(vertical = if (short) 6.dp else 16.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Image(painterResource(R.drawable.icon_foreground), null, Modifier.size(if (slim) 36.dp else 48.dp))
            Spacer(Modifier.width(if (slim) 8.dp else 12.dp))
            Column(Modifier.weight(1f)) {
                Text(data.account?.username ?: "Dayplify", style = if (slim) MaterialTheme.typography.titleMedium else MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(data.syncSummary(LocalContext.current, syncing, failure != null, lastSync, compact = true),
                    style = MaterialTheme.typography.bodySmall.copy(lineBreak = LineBreak.Heading), color = colors.onSurfaceVariant,
                    maxLines = if (pinned && data.waiting == 0) 2 else Int.MAX_VALUE, overflow = TextOverflow.Ellipsis)
            }
            Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
                Icon(Icons.Outlined.Settings, stringResource(R.string.settings))
            }
        }
    }
    val panel: @Composable ColumnScope.() -> Unit = {
        // A long sync status must not consume the whole navigation viewport.
        val scrollHeader = short || largeText
        if (!scrollHeader) accountHeader()
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            if (scrollHeader) accountHeader()
            smartViews.forEach { (key, title) -> if (key != TRASH) nav(key, stringResource(title)) }
            HorizontalDivider(Modifier.padding(horizontal = sectionInset, vertical = 12.dp))
            Text(stringResource(R.string.my_lists), Modifier.padding(horizontal = sectionInset).padding(bottom = 8.dp),
                style = MaterialTheme.typography.labelLarge, color = colors.onSurfaceVariant)
            data.listsIn(null).forEach { nav(it.id, it.title, it.listIcon) }
            data.groups.forEach { group ->
                key(group.id) {
                    val expanded = group.id !in collapsed
                    GroupHeader(group, expanded, itemModifier, slim, background,
                        toggle = { collapsed = if (expanded) collapsed + group.id else collapsed - group.id },
                        edit = { editList(it, group.id) })
                    if (expanded) {
                        val members = data.listsIn(group)
                        members.forEach { nav(it.id, it.title, it.listIcon, nested = true) }
                        if (members.isEmpty()) newList(nestedItem, group.id)
                    }
                }
            }
            Row(Modifier.fillMaxWidth().padding(end = itemInset),
                verticalAlignment = Alignment.CenterVertically) {
                newList(itemModifier.weight(1f))
                IconButton(onClick = { editList(ListAction.NEW_GROUP, null) }) {
                    Icon(Icons.Outlined.CreateNewFolder, stringResource(R.string.new_group), tint = colors.primary)
                }
            }
        }
        HorizontalDivider(Modifier.padding(horizontal = sectionInset))
        nav(TRASH, stringResource(R.string.recently_deleted))
    }
    if (pinned) {
        PermanentDrawerSheet(Modifier.width(width).testTag("pinned-lists"), drawerContainerColor = background,
            windowInsets = WindowInsets(0), content = panel)
    } else {
        ModalDrawerSheet(drawerState = drawerState, drawerContainerColor = background,
            modifier = Modifier.widthIn(max = 336.dp), content = panel)
    }
}

@Composable
private fun GroupHeader(group: Item, expanded: Boolean, modifier: Modifier, slim: Boolean, background: Color,
                        toggle: () -> Unit, edit: (ListAction) -> Unit) {
    var menu by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().padding(end = if (slim) 6.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically) {
        NavigationDrawerItem(
            label = { Text(group.title, fontWeight = FontWeight.SemiBold, fontSize = if (slim) 14.sp else 16.sp,
                maxLines = if (slim) 2 else 1, overflow = TextOverflow.Ellipsis) },
            icon = {
                Icon(if (expanded) Icons.Outlined.ExpandMore else Icons.Outlined.ChevronRight,
                    stringResource(if (expanded) R.string.collapse_group else R.string.expand_group))
            },
            selected = false, onClick = toggle, modifier = modifier.weight(1f),
            colors = NavigationDrawerItemDefaults.colors(unselectedContainerColor = background)
        )
        Box {
            SimpleAction(stringResource(R.string.group_options, group.title), Icons.Outlined.MoreVert) { menu = true }
            PredictiveDropdownMenu(menu, { menu = false }) {
                listOf(ListAction.NEW_LIST, ListAction.RENAME_GROUP, ListAction.UNGROUP).forEach { action ->
                    DropdownMenuItem(text = { Text(stringResource(if (action == ListAction.NEW_LIST) R.string.new_list_in_group else action.label)) },
                        onClick = { menu = false; edit(action) })
                }
            }
        }
    }
}
