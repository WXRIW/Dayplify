package com.wxriw.dayplify.ui

import androidx.compose.ui.unit.dp
import org.junit.Assert.*
import org.junit.Test

class WorkspaceLayoutTest {
    @Test fun breakpointsUseAvailableWidth() {
        assertFalse(workspaceLayout(599.dp).permanentNavigation)
        assertTrue(workspaceLayout(600.dp).permanentNavigation)
        assertFalse(workspaceLayout(839.dp).sideBySide)
        assertTrue(workspaceLayout(840.dp).sideBySide)
    }

    @Test fun tabletPanesLeaveSpaceForTasks() {
        for (width in 600..2400) {
            val layout = workspaceLayout(width.dp)
            assertTrue(layout.navigation in 208.dp..312.dp)
            assertTrue(width.dp - layout.navigation - layout.details >= 320.dp)
            if (width >= 840) assertTrue(layout.details in 304.dp..480.dp)
        }
    }
}
