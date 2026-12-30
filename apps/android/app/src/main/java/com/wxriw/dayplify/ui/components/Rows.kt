package com.wxriw.dayplify.ui.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.wxriw.dayplify.R

@Composable
fun Section(content: @Composable ColumnScope.() -> Unit) {
    Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(18.dp), color = MaterialTheme.colorScheme.surface) {
        Column(content = content)
    }
}

@Composable
fun SettingRow(icon: ImageVector, label: String, note: String? = null, active: Boolean = false,
               remove: (() -> Unit)? = null, removeLabel: String? = null, emoji: String? = null,
               actionLabel: String? = null, showActionLabel: Boolean = false, action: (() -> Unit)? = null) {
    val colors = MaterialTheme.colorScheme
    val link = if (action == null) Modifier else Modifier.clickable(onClickLabel = actionLabel, onClick = action)
    // Match the 48 dp control and 16 dp text inset used by the editable rows.
    Row(Modifier.fillMaxWidth().then(link).heightIn(min = if (note == null) 56.dp else 72.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
            LeadingIcon(icon, emoji, if (active) colors.primary else colors.onSurfaceVariant)
        }
        Column(Modifier.weight(1f).padding(horizontal = 16.dp, vertical = 10.dp)) {
            Text(label, style = MaterialTheme.typography.bodyLarge, color = if (active) colors.primary else colors.onSurface)
            if (showActionLabel && actionLabel != null) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (note != null) Text(note, style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
                    Text(actionLabel, style = MaterialTheme.typography.bodyMedium, color = colors.primary)
                }
            } else if (note != null) Text(note, style = MaterialTheme.typography.bodyMedium, color = colors.onSurfaceVariant)
        }
        if (remove != null) SimpleAction(removeLabel ?: stringResource(R.string.remove_action, label), Icons.Outlined.Close, remove)
    }
}

@Composable
fun LeadingIcon(icon: ImageVector, emoji: String?, tint: Color = LocalContentColor.current) {
    if (emoji == null) Icon(icon, null, tint = tint)
    else with(LocalDensity.current) {
        // List emoji occupy the same slot as the vector icons at every font scale.
        Text(emoji, modifier = Modifier.width(24.dp), textAlign = TextAlign.Center,
            fontSize = 20.dp.toSp(), lineHeight = 24.dp.toSp(), maxLines = 1)
    }
}

@Composable
fun SimpleAction(label: String, icon: ImageVector, click: () -> Unit) {
    IconButton(onClick = click) { Icon(icon, contentDescription = label) }
}

@Composable
internal fun ChoiceRow(label: String, selected: Boolean, enabled: Boolean = true, choose: () -> Unit) {
    Row(Modifier.fillMaxWidth().selectable(selected, enabled, Role.RadioButton, onClick = choose),
        verticalAlignment = Alignment.CenterVertically) {
        // Keep a single selection target for the radio button and its label.
        Box(Modifier.size(48.dp), contentAlignment = Alignment.Center) {
            RadioButton(selected, onClick = null, enabled = enabled)
        }
        Text(label, Modifier.padding(vertical = 8.dp))
    }
}
