package org.plentysoftware.clock

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset

/** Which event shows at the top of the Alarms tab. */
class NextEventTest {
    private val zone = ZoneId.of("Australia/Brisbane")
    private fun at(day: LocalDate, h: Int, m: Int = 0) = day.atTime(h, m).atZone(zone).toInstant().toEpochMilli()
    private fun allDay(id: Long, day: LocalDate) = NextEvent.Event(id, "All day $id", day.atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(),
        day.plusDays(1).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli(), true)
    private val today = LocalDate.of(2026, 12, 4)
    private val now = at(today, 9, 0)

    @Test fun theNextTimedEventThatHasNotStarted() {
        val events = listOf(
            NextEvent.Event(1, "Started already", at(today, 8), at(today, 10), false),
            NextEvent.Event(2, "Later", at(today, 15), at(today, 16), false),
            NextEvent.Event(3, "Sooner", at(today, 11), at(today, 12), false),
        )
        assertEquals(3L, NextEvent.pick(events, now, zone)?.id)
    }

    @Test fun aTimedEventComesBeforeAnAllDayOne() {
        val events = listOf(allDay(1, today), NextEvent.Event(2, "Dentist", at(today.plusDays(2), 9, 30), at(today.plusDays(2), 10), false))
        assertEquals(2L, NextEvent.pick(events, now, zone)?.id)
    }

    @Test fun withNoTimedEventsTheNextAllDayOneFromToday() {
        // yesterday's all-day day ends at 10 am here (midnight UTC): still "not ended", but it's yesterday's
        val events = listOf(allDay(1, today.minusDays(1)), allDay(2, today.plusDays(3)), allDay(3, today))
        assertEquals(3L, NextEvent.pick(events, now, zone)?.id)
    }

    @Test fun nothingWhenTheCalendarIsEmpty() {
        assertNull(NextEvent.pick(emptyList(), now, zone))
        assertNull(NextEvent.pick(listOf(NextEvent.Event(1, "Over", at(today, 7), at(today, 8), false)), now, zone))
    }
}
