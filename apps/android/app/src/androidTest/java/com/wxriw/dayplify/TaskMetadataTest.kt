package com.wxriw.dayplify

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.Notes
import androidx.compose.material.icons.outlined.AttachFile
import androidx.compose.material.icons.outlined.NotificationsNone
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.wxriw.dayplify.ui.tasks.TaskMetadata
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test

class TaskMetadataTest {
    @get:Rule val ui = createAndroidComposeRule<MainActivity>()

    @Test fun dotsSeparateVisibleGroupsOnly() {
        val host = ui.activity
        val icons = listOf(
            R.string.has_a_reminder to Icons.Outlined.NotificationsNone,
            R.string.has_attachments to Icons.Outlined.AttachFile,
            R.string.has_notes to Icons.AutoMirrored.Outlined.Notes
        )
        ui.runOnUiThread {
            val root = ComposeView(host)
            host.setContentView(root)
            root.setContent {
                CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) {
                    Column(Modifier.systemBarsPadding().testTag("hints").background(Color.White).padding(12.dp)) {
                        TaskMetadata("A", "1/2", "Today", false, icons, Color.Black)
                        Box(Modifier.width(36.dp)) {
                            TaskMetadata("Work", "0/3", null, false, emptyList(), Color.Black)
                        }
                    }
                }
            }
        }
        fun textBounds(text: String) = ui.onNodeWithText(text, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        fun descriptionBounds(label: String) =
            ui.onNodeWithContentDescription(label, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        val list = textBounds("A")
        val progress = textBounds("1/2")
        val due = descriptionBounds(host.getString(R.string.due_on, "Today"))
        val (bell, clip, notes) = icons.map { descriptionBounds(host.getString(it.first)) }
        assertTrue(list.right < progress.left && progress.right < due.left && due.right < bell.left)
        assertTrue(bell.right < clip.left && clip.right < notes.left)
        assertTrue(textBounds("0/3").top > textBounds("Work").bottom)
        assertEquals(list.left, textBounds("0/3").left, 1f)

        val hints = ui.onNodeWithTag("hints")
        val origin = hints.fetchSemanticsNode().boundsInRoot.topLeft
        val pixels = hints.captureToImage().toPixelMap()
        fun ink(x: Float, y: Float) = pixels[(x - origin.x).toInt(), (y - origin.y).toInt()].red < .8f
        val halfGap = (progress.left - list.right) / 2
        assertEquals(with(ui.density) { 5.dp.toPx() }, halfGap, 1f)
        for (item in listOf(progress, due, bell)) assertTrue(ink(item.left - halfGap, item.center.y))
        for (item in listOf(list, textBounds("Work"), textBounds("0/3"))) {
            assertFalse(ink(item.left - halfGap, item.center.y))
        }
        assertFalse(ink((bell.right + clip.left) / 2, clip.center.y))
        assertFalse(ink((clip.right + notes.left) / 2, notes.center.y))
    }
}
