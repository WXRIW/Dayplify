package com.wxriw.dayplify.ui.tasks

import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ReminderTest {
    @Test fun acceptingTheDisplayedMinutePreservesImportedSeconds() {
        val instant = Instant.parse("2027-03-01T09:12:34.1234567+08:00")
        val at = instant.atZone(ZoneId.of("Asia/Shanghai"))
        assertEquals(instant, at.reminderAt(at.toLocalDate(), 9, 12))
        assertEquals(Instant.parse("2027-03-01T01:13:00Z"), at.reminderAt(at.toLocalDate(), 9, 13))
        assertEquals(Instant.parse("2027-03-02T01:12:00Z"), at.reminderAt(at.toLocalDate().plusDays(1), 9, 12))
    }

    @Test fun editingDuringTheRepeatedHourKeepsTheSelectedOffset() {
        val zone = ZoneId.of("America/New_York")
        for (hour in listOf("05", "06")) {
            val instant = Instant.parse("2027-11-07T${hour}:30:00Z")
            val at = instant.atZone(zone)
            assertEquals(instant, at.reminderAt(at.toLocalDate(), 1, 30))
            assertEquals(instant.plusSeconds(60), at.reminderAt(at.toLocalDate(), 1, 31))
        }
    }

    @Test fun skippedLocalTimeCannotSilentlyMoveAnHourLater() {
        val at = Instant.parse("2027-03-14T06:30:00Z").atZone(ZoneId.of("America/New_York"))
        val day = LocalDate.of(2027, 3, 14)
        assertNull(at.reminderAt(day, 2, 30))
        assertEquals(Instant.parse("2027-03-14T07:30:00Z"), at.reminderAt(day, 3, 30))
    }
}
