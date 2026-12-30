package com.wxriw.dayplify.ui.components

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenuPopup
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.DialogProperties
import com.wxriw.dayplify.ui.BackPreview

// Register inside the dialog or popup so its own window receives the gesture.
@Composable
internal fun PredictiveAlertDialog(
    onDismissRequest: () -> Unit,
    title: @Composable () -> Unit,
    text: @Composable () -> Unit,
    confirmButton: @Composable () -> Unit,
    dismissButton: (@Composable () -> Unit)? = null,
    dismissEnabled: Boolean = true
) {
    val back = remember { BackPreview() }
    AlertDialog(
        modifier = back.overlayModifier,
        onDismissRequest = onDismissRequest,
        properties = DialogProperties(dismissOnBackPress = dismissEnabled, dismissOnClickOutside = dismissEnabled),
        title = {
            back.Handler(enabled = dismissEnabled, onBack = onDismissRequest)
            title()
        },
        text = text,
        confirmButton = confirmButton,
        dismissButton = dismissButton
    )
}

@Composable
internal fun PredictiveDropdownMenu(
    expanded: Boolean,
    onDismissRequest: () -> Unit,
    content: @Composable ColumnScope.() -> Unit
) {
    val back = remember { BackPreview() }
    // DropdownMenu only applies its modifier to the items. Animate the popup surface too.
    DropdownMenuPopup(expanded, onDismissRequest, modifier = back.overlayModifier) {
        var fadedOut by remember { mutableStateOf(false) }
        back.Handler(enabled = expanded) {
            fadedOut = back.visible
            onDismissRequest()
        }
        // A completed gesture has already faded the menu out before Material starts its exit.
        if (!expanded && fadedOut) return@DropdownMenuPopup
        Surface(shape = MenuDefaults.shape, color = MenuDefaults.containerColor,
            tonalElevation = MenuDefaults.TonalElevation, shadowElevation = MenuDefaults.ShadowElevation) {
            Column(Modifier.padding(vertical = 8.dp).verticalScroll(rememberScrollState()), content = content)
        }
    }
}
