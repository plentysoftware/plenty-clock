package org.plentysoftware.clock

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId
import java.time.ZonedDateTime

/** Clock 0.5.0: groups, pausing, holidays, set dates, doubles, the new kinds of thing, and the waking-up extras. */
class FeaturesTest {
    private val zone = ZoneId.of("Australia/Brisbane")
    private fun at(y: Int, mo: Int, d: Int, h: Int, mi: Int) = ZonedDateTime.of(y, mo, d, h, mi, 0, 0, zone).toInstant().toEpochMilli()
    private fun newStore(): ClockStore = ClockStore.onFile(File(Files.createTempDirectory("clock").toFile(), "clock.json"))

    // 2026-12-07 is a Monday
    private val monday8am = at(2026, 12, 7, 8, 0)
    private val weekdays = ClockStore.Alarm(id = "w", hour = 6, minute = 30, days = setOf(1, 2, 3, 4, 5), setAt = 0)

    // ---------------------------------------------------------------- when alarms ring

    @Test fun aGroupThatsOffStopsItsAlarms() {
        val a = weekdays.copy(group = "g1")
        assertNull(Alarms.nextAt(a, monday8am, zone, Alarms.Rules(offGroups = setOf("g1"))))
        assertEquals(at(2026, 12, 8, 6, 30), Alarms.nextAt(a, monday8am, zone, Alarms.Rules(offGroups = setOf("other"))))
    }

    @Test fun pausedUntilADayRingsFromThatDay() {
        val r = Alarms.Rules(pausedUntil = LocalDate.of(2026, 12, 14))
        assertEquals(at(2026, 12, 14, 6, 30), Alarms.nextAt(weekdays, monday8am, zone, r))
    }

    @Test fun pausedLongerThanAWeekStillFindsTheRing() {
        val r = Alarms.Rules(pausedUntil = LocalDate.of(2027, 1, 27))
        // 27 January 2027 is a Wednesday
        assertEquals(at(2027, 1, 27, 6, 30), Alarms.nextAt(weekdays, monday8am, zone, r))
    }

    @Test fun holidaysAreSkippedOnlyByAlarmsThatSaySo() {
        val r = Alarms.Rules(holidays = setOf(LocalDate.of(2026, 12, 8), LocalDate.of(2026, 12, 9)))
        assertEquals(at(2026, 12, 10, 6, 30), Alarms.nextAt(weekdays.copy(holidays = true), monday8am, zone, r))
        assertEquals(at(2026, 12, 8, 6, 30), Alarms.nextAt(weekdays, monday8am, zone, r))
    }

    @Test fun aOneOffIgnoresHolidays() {
        val once = ClockStore.Alarm(hour = 9, minute = 0, holidays = true, setAt = monday8am)
        val r = Alarms.Rules(holidays = setOf(LocalDate.of(2026, 12, 7)))
        assertEquals(at(2026, 12, 7, 9, 0), Alarms.nextAt(once, monday8am, zone, r))
    }

    @Test fun anAlarmOnASetDate() {
        val dated = ClockStore.Alarm(hour = 5, minute = 0, date = "2026-12-19", setAt = monday8am)
        assertEquals(at(2026, 12, 19, 5, 0), Alarms.nextAt(dated, monday8am, zone))
        // gone by: it won't ring again
        assertNull(Alarms.nextAt(dated, at(2026, 12, 19, 5, 1), zone))
        // paused over that date: it doesn't ring
        assertNull(Alarms.nextAt(dated, monday8am, zone, Alarms.Rules(pausedUntil = LocalDate.of(2026, 12, 20))))
    }

    @Test fun oldBehaviourIsUnchangedWithNoRules() {
        assertEquals(at(2026, 12, 8, 6, 30), Alarms.nextAt(weekdays, monday8am, zone))
    }

    // ---------------------------------------------------------------- doubles

    @Test fun doubledTimersAreMadeOneKeepingTheServersCopy() {
        val s = newStore()
        s.fromServer(ClockStore.TimerPreset(id = "server-1", seconds = 60), "server-1", 3, false)
        s.fromServer(ClockStore.TimerPreset(id = "server-2", seconds = 60), "server-2", 9, false)
        assertTrue(s.presets().count { it.seconds == 60 && it.label.isEmpty() } >= 2)
        s.removeDoubles()
        val left = s.presets().filter { it.seconds == 60 && it.label.isEmpty() }
        assertEquals(1, left.size)
        assertEquals("server-1", left[0].id)
        // the other one goes as a delete, so your other phones lose it too
        assertTrue(s.allRaw().any { it.id == "server-2" && it.deleted && it.dirty })
        assertEquals(listOf(60, 300, 420, 600), s.presets().map { it.seconds })
    }

    @Test fun differentTimersAreNotTouched() {
        val s = newStore()
        s.put(ClockStore.TimerPreset(seconds = 60, label = "Tea"))
        assertEquals(0, s.removeDoubles())
        assertEquals(5, s.presets().size)
    }

    @Test fun doubledGroupsMoveTheirAlarms() {
        val s = newStore()
        s.fromServer(ClockStore.Group(id = "g1", name = "Work"), "g1", 2, false)
        s.put(ClockStore.Group(id = "g2", name = "work "))
        s.put(ClockStore.Alarm(id = "a", hour = 6, minute = 0, group = "g2"))
        s.removeDoubles()
        assertEquals(listOf("g1"), s.groups().map { it.id })
        assertEquals("g1", s.alarm("a")!!.group)
    }

    // ---------------------------------------------------------------- the new kinds, through JSON

    @Test fun newAlarmFieldsGoThroughJson() {
        val a = ClockStore.Alarm(
            id = "x", type = ClockStore.WAKE, sleepMinutes = 450, bedtime = false, date = "2026-12-19", group = "g", challenge = "type",
            awake = "on", readout = "off", holidays = true, lights = false, pattern = Vibes.HEARTBEAT,
        )
        val back = ClockStore.fromJson(ClockStore.itemJson(a)) as ClockStore.Alarm
        assertEquals(a.copy(setAt = back.setAt), back)
    }

    @Test fun oldAlarmsReadWithTheDefaults() {
        val o = JSONObject().put("kind", "alarm").put("id", "old").put("hour", 7).put("minute", 15)
        val a = ClockStore.fromJson(o) as ClockStore.Alarm
        assertEquals(ClockStore.STANDARD, a.type)
        assertEquals(ClockStore.DEFAULT, a.challenge)
        assertEquals("", a.date)
        assertFalse(a.holidays)
    }

    @Test fun badValuesAreCleanedUp() {
        val o = JSONObject().put("kind", "alarm").put("id", "bad").put("type", "nap").put("challenge", "maths").put("date", "next tuesday")
            .put("pattern", "earthquake").put("sleepMinutes", 5)
        val a = ClockStore.fromJson(o) as ClockStore.Alarm
        assertEquals(ClockStore.STANDARD, a.type)
        assertEquals(ClockStore.DEFAULT, a.challenge)
        assertEquals("", a.date)
        assertEquals("", a.pattern)
        assertEquals(60, a.sleepMinutes)
    }

    @Test fun savedTimesGroupsAndPresetsGoThroughJson() {
        val t = ClockStore.SavedTime(id = "t", name = "Run", total = 1000, laps = listOf(400, 1000), at = 5)
        assertEquals(t, ClockStore.fromJson(ClockStore.itemJson(t)))
        val g = ClockStore.Group(id = "g", name = "Night shift", on = false, order = 2)
        assertEquals(g, ClockStore.fromJson(ClockStore.itemJson(g)))
        val p = ClockStore.TimerPreset(id = "p", seconds = 90, label = "Tablets", order = 3, repeat = true)
        assertEquals(p, ClockStore.fromJson(ClockStore.itemJson(p)))
    }

    @Test fun aGroupWithNoNameIsLeftOut() {
        assertNull(ClockStore.fromJson(JSONObject().put("kind", "group").put("id", "g").put("name", "  ")))
    }

    // ---------------------------------------------------------------- waking up

    @Test fun theWordsAreShortPlainAndPlenty() {
        assertTrue(Words.ALL.size >= 100)
        assertTrue(Words.ALL.all { it.length <= 10 && it.all { c -> c in 'a'..'z' } })
        assertEquals(Words.ALL.size, Words.ALL.toSet().size)
    }

    @Test fun typingTheWordIgnoresCapitalsAndSpaces() {
        assertTrue(Words.matches("koala", " Koala "))
        assertFalse(Words.matches("koala", "koal"))
        val w = Words.pick()
        assertTrue(w != Words.pick(not = w) || Words.ALL.size == 1)
    }

    @Test fun sleepZones() {
        assertEquals(Sleep.RED, Sleep.zone(5 * 60 + 59))
        assertEquals(Sleep.YELLOW, Sleep.zone(6 * 60 + 30))
        assertEquals(Sleep.GREEN, Sleep.zone(8 * 60))
        assertEquals(Sleep.GREEN, Sleep.zone(9 * 60))
        assertEquals(Sleep.YELLOW, Sleep.zone(11 * 60))
    }

    @Test fun sleepCyclesBeforeA630Alarm() {
        val c = Sleep.cycles(6, 30)
        assertEquals(listOf(540, 450, 360), c.map { it.first })
        // 9 h of sleep plus 15 minutes to fall asleep: in bed by 9:15 pm
        assertEquals(LocalTime.of(21, 15), c[0].second)
        assertEquals(LocalTime.of(22, 45), c[1].second)
    }

    @Test fun snoozesGetShorterButNotTooShort() {
        assertEquals(10, Ringing.shorter(10, 0))
        assertEquals(8, Ringing.shorter(10, 1))
        assertEquals(5, Ringing.shorter(10, 2))
        assertEquals(3, Ringing.shorter(10, 5))
        assertEquals(1, Ringing.shorter(1, 4))
    }

    @Test fun intervalPhases() {
        // 40 s work, 20 s rest, 3 rounds: 40+20+40+20+40 = 160 s
        assertEquals(Intervals.Phase(1, true, 40_000, false), Intervals.phase(40, 20, 3, 0))
        assertEquals(Intervals.Phase(1, false, 20_000, false), Intervals.phase(40, 20, 3, 40_000))
        assertEquals(Intervals.Phase(2, true, 40_000, false), Intervals.phase(40, 20, 3, 60_000))
        assertEquals(Intervals.Phase(3, true, 1_000, false), Intervals.phase(40, 20, 3, 159_000))
        assertTrue(Intervals.phase(40, 20, 3, 160_000).done)
    }

    @Test fun aQuoteForEachDay() {
        assertNotNull(Quotes.today(LocalDate.of(2026, 12, 7)))
        assertTrue(Quotes.ALL.all { it.split(' ').size < 20 })
    }

    @Test fun ordinals() {
        assertEquals(listOf("1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "31st"),
            listOf(1, 2, 3, 4, 11, 12, 13, 21, 22, 31).map { Readout.ordinal(it) })
    }
}
