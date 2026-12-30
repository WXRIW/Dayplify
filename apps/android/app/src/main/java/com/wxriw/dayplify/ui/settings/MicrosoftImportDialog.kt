package com.wxriw.dayplify.ui.settings

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.selection.triStateToggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import com.wxriw.dayplify.data.Snapshot
import com.wxriw.dayplify.microsoft.ImportStep
import com.wxriw.dayplify.microsoft.JsonExport
import com.wxriw.dayplify.microsoft.MicrosoftImport
import com.wxriw.dayplify.microsoft.MicrosoftPage
import com.wxriw.dayplify.R
import com.wxriw.dayplify.ui.components.PredictiveAlertDialog

@Composable
internal fun MicrosoftImportDialog(controller: MicrosoftImport, data: Snapshot, page: MicrosoftPage) {
    if (page.step == ImportStep.Authorized || page.step == ImportStep.AuthorizationFailed) {
        MicrosoftAuthorizationResult(page, onClose = controller::cancel,
            onAction = if (page.canChooseLists) controller::chooseLists else controller::signInAgain)
        return
    }
    val saving = page.step == ImportStep.Saving || page.exporting
    PredictiveAlertDialog(
        onDismissRequest = controller::cancel,
        dismissEnabled = !saving,
        title = {
            Text(stringResource(when (page.step) {
                ImportStep.Choose -> R.string.microsoft_choose_lists
                ImportStep.Review -> R.string.import_preview
                else -> R.string.microsoft_to_do
            }))
        },
        text = {
            when (page.step) {
                ImportStep.Choose -> MicrosoftChoices(controller, page)
                ImportStep.Review -> Column(Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ImportSummary(data, requireNotNull(page.summary))
                    if (!page.attachments) AttachmentWarning()
                    TextButton(enabled = page.canReview, onClick = controller::chooseAgain) {
                        Text(stringResource(R.string.microsoft_change_lists))
                    }
                    HorizontalDivider()
                    SaveMicrosoftJson(controller, page)
                }
                ImportStep.Failed -> Text(page.error.orEmpty(), Modifier.verticalScroll(rememberScrollState()),
                    color = MaterialTheme.colorScheme.error)
                else -> Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                    Text(stringResource(when (page.step) {
                        ImportStep.Browser -> R.string.microsoft_sign_in_pending
                        ImportStep.Loading -> R.string.microsoft_reading_lists
                        ImportStep.Downloading -> R.string.microsoft_preparing_preview
                        else -> R.string.microsoft_importing
                    }))
                }
            }
        },
        dismissButton = {
            if (!saving) TextButton(onClick = controller::cancel) { Text(stringResource(R.string.cancel)) }
        },
        confirmButton = {
            when (page.step) {
                ImportStep.Choose -> TextButton(enabled = page.selected.isNotEmpty(), onClick = controller::preview) {
                    Text(stringResource(R.string.microsoft_preview))
                }
                ImportStep.Review -> {
                    TextButton(enabled = page.canConfirm, onClick = controller::confirm) {
                        Text(stringResource(R.string.confirm_import))
                    }
                }
                ImportStep.Failed -> TextButton(onClick = controller::signInAgain) {
                    Text(stringResource(R.string.retry))
                }
                else -> Unit
            }
        }
    )
}

@Composable
private fun SaveMicrosoftJson(controller: MicrosoftImport, page: MicrosoftPage) {
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json"),
        controller::exportTo)
    Text(stringResource(if (page.attachments) R.string.microsoft_json_contents
        else R.string.microsoft_json_no_attachments), style = MaterialTheme.typography.bodySmall)
    when (page.export) {
        JsonExport.Saved -> Text(stringResource(R.string.microsoft_json_saved), color = MaterialTheme.colorScheme.primary)
        JsonExport.Failed -> Text(stringResource(R.string.microsoft_json_failed), color = MaterialTheme.colorScheme.error)
        else -> Unit
    }
    OutlinedButton(enabled = page.canReview, onClick = {
        controller.chooseExport { picker.launch("Microsoft-To-Do.json") }
    }) {
        Text(stringResource(if (page.export == JsonExport.Writing) R.string.microsoft_saving_json
            else R.string.microsoft_save_json))
    }
}

@Composable
private fun MicrosoftChoices(controller: MicrosoftImport, page: MicrosoftPage) {
    if (page.lists.isEmpty()) {
        Text(stringResource(R.string.microsoft_empty))
        return
    }
    val all = when (page.selected.size) {
        0 -> ToggleableState.Off
        page.lists.size -> ToggleableState.On
        else -> ToggleableState.Indeterminate
    }
    LazyColumn {
        page.error?.let { message ->
            item {
                Text(message, color = MaterialTheme.colorScheme.error)
                TextButton(onClick = controller::signInAgain) { Text(stringResource(R.string.microsoft_sign_in_again)) }
            }
        }
        item {
            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).triStateToggleable(all, role = Role.Checkbox) {
                controller.select(null, all != ToggleableState.On)
            }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                TriStateCheckbox(state = all, onClick = null)
                Text(stringResource(R.string.microsoft_select_all, page.selected.size, page.lists.size),
                    style = MaterialTheme.typography.titleSmall)
            }
            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .toggleable(page.attachments, role = Role.Switch, onValueChange = controller::attachments),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(stringResource(R.string.microsoft_include_attachments), Modifier.weight(1f))
                Switch(checked = page.attachments, onCheckedChange = null)
            }
            if (!page.attachments) AttachmentWarning()
            HorizontalDivider()
        }
        items(page.lists) { list ->
            val checked = list.id in page.selected
            Row(Modifier.fillMaxWidth().heightIn(min = 48.dp)
                .toggleable(checked, role = Role.Checkbox) { controller.select(list.id, it) }
                .padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Checkbox(checked = checked, onCheckedChange = null)
                Column {
                    Text(list.name)
                    if (list.shared) Text(stringResource(R.string.microsoft_shared),
                        style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
                }
            }
        }
    }
}

@Composable
private fun AttachmentWarning() {
    Text(stringResource(R.string.microsoft_no_backfill), Modifier.padding(vertical = 4.dp),
        color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodyMedium)
}
