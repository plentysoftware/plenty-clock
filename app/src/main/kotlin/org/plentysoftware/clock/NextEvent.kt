package org.plentysoftware.clock

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.provider.CalendarContract
import android.text.format.DateFormat
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.TextStyle
import java.util.Date
import java.util.Locale

/**
 * The next event in your calendar, at the top of the Alarms tab: off until it's turned on in Settings, Alarms,
 * and only with calendar access (asked for then). It reads the phone's calendars (where Plenty Calendar and
 * other calendar apps keep their events), only the next two weeks, only on this phone, and nothing is kept or
 * sent anywhere. Without access, or turned off, Clock reads nothing.
 */
object NextEvent {
    data class Event(val id: Long, val title: String, val begin: Long, val end: Long, val allDay: Boolean)

    /** How far ahead it looks. */
    private const val AHEAD = 14 * 24 * 3600_000L

    fun allowed(c: Context) = c.checkSelfPermission(Manifest.permission.READ_CALENDAR) == PackageManager.PERMISSION_GRANTED

    /** Turned on, and allowed. */
    fun shown(c: Context) = ClockPrefs(c).nextEvent && allowed(c)

    /**
     * The next event that hasn't started yet, or, with none in the next two weeks, the next all-day day (today's
     * included). Declined ones and hidden calendars are left out. Null if there's none, or it can't be read.
     * Reads the calendar: call it away from the screen's thread.
     */
    fun find(c: Context, now: Long = System.currentTimeMillis()): Event? {
        if (!shown(c)) return null
        val uri = CalendarContract.Instances.CONTENT_URI.buildUpon().also {
            ContentUris.appendId(it, now - 24 * 3600_000L)
            ContentUris.appendId(it, now + AHEAD)
        }.build()
        val cols = arrayOf(
            CalendarContract.Instances.EVENT_ID, CalendarContract.Instances.TITLE, CalendarContract.Instances.BEGIN,
            CalendarContract.Instances.END, CalendarContract.Instances.ALL_DAY,
        )
        val where = "${CalendarContract.Instances.VISIBLE} = 1 AND ${CalendarContract.Instances.SELF_ATTENDEE_STATUS} != ${CalendarContract.Attendees.ATTENDEE_STATUS_DECLINED}" +
            " AND ${CalendarContract.Instances.END} > ?"
        val found = ArrayList<Event>()
        try {
            c.contentResolver.query(uri, cols, where, arrayOf(now.toString()), "${CalendarContract.Instances.BEGIN} ASC")?.use { cur ->
                while (cur.moveToNext() && found.size < 200) {
                    found.add(Event(cur.getLong(0), cur.getString(1).orEmpty().trim().take(ClockStore.MAX_LABEL), cur.getLong(2), cur.getLong(3), cur.getInt(4) == 1))
                }
            }
        } catch (_: Exception) {
            // access taken away, or no calendar storage on this phone
            return null
        }
        return pick(found, now)
    }

    /** From what's in the calendar: the next timed event, else the next all-day one (see [find]). */
    fun pick(events: List<Event>, now: Long, zone: ZoneId = ZoneId.systemDefault()): Event? {
        val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
        return events.filter { !it.allDay && it.begin >= now }.minByOrNull { it.begin }
            ?: events.filter { it.allDay && allDayDate(it) >= today }.minByOrNull { it.begin }
    }

    /** An all-day event's day: Android keeps it as midnight UTC. */
    private fun allDayDate(e: Event): LocalDate = Instant.ofEpochMilli(e.begin).atZone(ZoneOffset.UTC).toLocalDate()

    /** "Today, 3:00 pm", "Tomorrow, all day", "Tuesday, 9:30 am", "Tue 23 Dec, 9:30 am". */
    fun whenText(c: Context, e: Event, now: Long = System.currentTimeMillis(), zone: ZoneId = ZoneId.systemDefault()): String {
        val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
        val day = if (e.allDay) allDayDate(e) else Instant.ofEpochMilli(e.begin).atZone(zone).toLocalDate()
        val dayText = when {
            day == today -> c.getString(R.string.clk_today)
            day == today.plusDays(1) -> c.getString(R.string.clk_tomorrow)
            day.isBefore(today.plusDays(7)) -> day.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.getDefault())
            else -> DateFormat.format(DateFormat.getBestDateTimePattern(Locale.getDefault(), "EEEdMMM"), Date.from(day.atStartOfDay(zone).toInstant())).toString()
        }
        val time = if (e.allDay) c.getString(R.string.clk_all_day) else timeOfDay(c, Instant.ofEpochMilli(e.begin).atZone(zone))
        return c.getString(R.string.clk_event_when, dayText, time)
    }

    /** "9:30 am" like the rest of Clock (or "09:30" on a 24-hour phone). */
    private fun timeOfDay(c: Context, t: java.time.ZonedDateTime): String {
        if (DateFormat.is24HourFormat(c)) return "%d:%02d".format(t.hour, t.minute)
        val h = if (t.hour % 12 == 0) 12 else t.hour % 12
        return "%d:%02d %s".format(h, t.minute, c.getString(if (t.hour < 12) R.string.clk_am else R.string.clk_pm))
    }

    /** Opens the event in the phone's calendar app. */
    fun open(c: Context, e: Event) {
        val i = Intent(Intent.ACTION_VIEW, ContentUris.withAppendedId(CalendarContract.Events.CONTENT_URI, e.id))
            .putExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, e.begin)
            .putExtra(CalendarContract.EXTRA_EVENT_END_TIME, e.end)
        try {
            c.startActivity(i)
        } catch (_: Exception) {
        }
    }
}
