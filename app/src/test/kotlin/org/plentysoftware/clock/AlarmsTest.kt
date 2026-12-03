package org.plentysoftware.clock

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.ZoneId
import java.time.ZonedDateTime

class AlarmsTest {
    private val zone = ZoneId.of("Australia/Brisbane")
    private fun at(y: Int, mo: Int, d: Int, h: Int, mi: Int) = ZonedDateTime.of(y, mo, d, h, mi, 0, 0, zone).toInstant().toEpochMilli()

    // Thursday 3 December 2026, 7:49 am
    private val now = at(2026, 12, 3, 7, 49)

    @Test fun onceLaterToday() {
        val a = ClockStore.Alarm(hour = 9, minute = 0, setAt = now)
        assertEquals(at(2026, 12, 3, 9, 0), Alarms.nextAt(a, now, zone))
    }

    @Test fun onceTomorrowWhenPassed() {
        val a = ClockStore.Alarm(hour = 5, minute = 30, setAt = now)
        assertEquals(at(2026, 12, 4, 5, 30), Alarms.nextAt(a, now, zone))
    }

    @Test fun weekdaysSkipTheWeekend() {
        val a = ClockStore.Alarm(hour = 5, minute = 30, days = setOf(1, 2, 3, 4, 5))
        assertEquals(at(2026, 12, 4, 5, 30), Alarms.nextAt(a, now, zone))
        val friday = at(2026, 12, 4, 6, 0)
        assertEquals(at(2026, 12, 7, 5, 30), Alarms.nextAt(a, friday, zone))
    }

    @Test fun weekendsOnly() {
        val a = ClockStore.Alarm(hour = 7, minute = 0, days = setOf(6, 7))
        assertEquals(at(2026, 12, 5, 7, 0), Alarms.nextAt(a, now, zone))
    }

    @Test fun skippingTheNextOne() {
        val a = ClockStore.Alarm(hour = 5, minute = 30, days = setOf(1, 2, 3, 4, 5), skipUntil = at(2026, 12, 4, 5, 30))
        assertEquals(at(2026, 12, 7, 5, 30), Alarms.nextAt(a, now, zone))
    }

    @Test fun offNeverRings() {
        assertNull(Alarms.nextAt(ClockStore.Alarm(on = false), now, zone))
    }

    @Test fun sameDayLaterRings() {
        val a = ClockStore.Alarm(hour = 18, minute = 45, days = setOf(4))
        assertEquals(at(2026, 12, 3, 18, 45), Alarms.nextAt(a, now, zone))
    }

    @Test fun stopwatchFormat() {
        assertEquals("0:01.50", Stopwatch.format(1500))
        assertEquals("1:02:03.4", Stopwatch.format(3_723_400))
    }
}
