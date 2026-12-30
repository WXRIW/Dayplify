package com.wxriw.dayplify.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.TaskAlt
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.Dp
import com.wxriw.dayplify.R

internal data class WorkspaceLayout(val navigation: Dp, val details: Dp) {
    val permanentNavigation get() = navigation > 0.dp
    val sideBySide get() = details > 0.dp
}

// Use the space actually allocated to this window, including when it is resized in split screen.
internal fun workspaceLayout(width: Dp) = when {
    width < 600.dp -> WorkspaceLayout(0.dp, 0.dp)
    width < 840.dp -> WorkspaceLayout((width * 0.34f).coerceIn(216.dp, 280.dp), 0.dp)
    else -> WorkspaceLayout(
        navigation = (width * 0.24f).coerceIn(208.dp, 312.dp),
        details = (width * 0.35f).coerceIn(304.dp, 480.dp)
    )
}

@Composable
internal fun EmptyTaskDetails() {
    val colors = MaterialTheme.colorScheme
    Column(
        Modifier.fillMaxSize().testTag("empty-details").padding(32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center
    ) {
        Box(Modifier.size(76.dp).background(colors.primaryContainer, CircleShape),
            contentAlignment = Alignment.Center) {
            Icon(Icons.Outlined.TaskAlt, null, Modifier.size(36.dp), tint = colors.onPrimaryContainer)
        }
        Spacer(Modifier.height(20.dp))
        Text(stringResource(R.string.choose_task_for_details), color = colors.onSurfaceVariant,
            style = MaterialTheme.typography.bodyLarge, textAlign = TextAlign.Center)
    }
}
