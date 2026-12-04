package org.plentysoftware.clock

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.provider.CalendarContract

/**
 * Debug builds only, for the screen checks (tools/sizes.py), from adb:
 *   am broadcast -a org.plentysoftware.clock.debug.CHECK -p <package> --es do ring_alarm [--es label "…"]
 *   … --es do ring_timer | stop | seed | true_black --ez on false
 */
class DebugCheck : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.getStringExtra("do")) {
            "ring_alarm" -> {
                val store = ClockStore.get(context)
                val label = intent.getStringExtra("label") ?: "Sam's early start"
                if (store.alarm(ID) == null) store.put(ClockStore.Alarm(id = ID, hour = 6, minute = 30, label = label, on = false))
                else store.put(store.alarm(ID)!!.copy(label = label))
                // the way a real alarm rings: Android's alarm clock, in two seconds
                val am = context.getSystemService(android.app.AlarmManager::class.java)
                val show = android.app.PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), android.app.PendingIntent.FLAG_IMMUTABLE)
                am.setAlarmClock(android.app.AlarmManager.AlarmClockInfo(System.currentTimeMillis() + 2000, show), Alarms.ring(context, ID))
            }
            // a real timer of two seconds
            "ring_timer" -> Timers.start(context, 2, intent.getStringExtra("label") ?: "Pasta")
            "stop" -> Ringing.stop(context)
            // something on every tab, with long names and big numbers
            "seed" -> {
                val store = ClockStore.get(context)
                if (store.alarms().none { it.label == "Work" }) {
                    store.put(ClockStore.Alarm(hour = 6, minute = 30, days = setOf(1, 2, 3, 4, 5), label = "Work"))
                    store.put(ClockStore.Alarm(hour = 12, minute = 45, label = "Sam's very long alarm name, to see that it wraps and nothing runs off the card"))
                    store.put(ClockStore.Alarm(hour = 23, minute = 58, days = setOf(6, 7), on = false))
                    store.put(ClockStore.City(zone = "America/Los_Angeles", name = "Los Angeles", order = 0))
                    store.put(ClockStore.City(zone = "Asia/Kolkata", name = "Kolkata", order = 1))
                    store.put(ClockStore.City(zone = "America/Argentina/ComodRivadavia", name = "Comodoro Rivadavia (a very long city name)", order = 2))
                    Timers.start(context, 5400, "Roast lamb for Sunday lunch with the whole family")
                    Stopwatch.start(context)
                    Stopwatch.lap(context)
                }
            }
            // a one-off alarm a few minutes from now (the locked-restart check)
            "alarm_in" -> {
                val mins = intent.getIntExtra("minutes", 4)
                val at = java.time.ZonedDateTime.now().plusMinutes(mins.toLong())
                val store = ClockStore.get(context)
                store.alarms().filter { it.label == LOCKED_LABEL }.forEach { store.delete(it.id) }
                store.put(ClockStore.Alarm(hour = at.hour, minute = at.minute, label = LOCKED_LABEL, on = true))
                android.util.Log.i("PlentyCheck", "alarm_in ${at.hour}:${at.minute}")
            }
            // how the locked-restart alarm is now, in the log
            "report" -> ClockStore.get(context).alarms().filter { it.label == LOCKED_LABEL }.forEach {
                android.util.Log.i("PlentyCheck", "locked_alarm on=${it.on}")
            }
            // a local test calendar with one event tomorrow at 9:30, and "Next calendar event" on
            "calendar" -> {
                try {
                    calendar(context)
                    ClockPrefs(context).nextEvent = true
                } catch (e: Exception) {
                    android.util.Log.w("PlentyCheck", "calendar: $e")
                }
            }
                        "true_black" -> org.plentysoftware.theme.PlentyTheme.setTrueBlack(context, intent.getBooleanExtra("on", true))
        }
    }

    private fun calendar(c: Context) {
        val asAdapter = CalendarContract.Calendars.CONTENT_URI.buildUpon()
            .appendQueryParameter(CalendarContract.CALLER_IS_SYNCADAPTER, "true")
            .appendQueryParameter(CalendarContract.Calendars.ACCOUNT_NAME, "Plenty check")
            .appendQueryParameter(CalendarContract.Calendars.ACCOUNT_TYPE, CalendarContract.ACCOUNT_TYPE_LOCAL).build()
        val existing = c.contentResolver.query(CalendarContract.Calendars.CONTENT_URI, arrayOf(CalendarContract.Calendars._ID), "${CalendarContract.Calendars.ACCOUNT_NAME} = ?", arrayOf("Plenty check"), null)?.use { if (it.moveToFirst()) it.getLong(0) else null }
        val calId = existing ?: android.content.ContentUris.parseId(c.contentResolver.insert(asAdapter, android.content.ContentValues().apply {
            put(CalendarContract.Calendars.ACCOUNT_NAME, "Plenty check")
            put(CalendarContract.Calendars.ACCOUNT_TYPE, CalendarContract.ACCOUNT_TYPE_LOCAL)
            put(CalendarContract.Calendars.NAME, "Plenty check")
            put(CalendarContract.Calendars.CALENDAR_DISPLAY_NAME, "Plenty check")
            put(CalendarContract.Calendars.CALENDAR_COLOR, 0xFF2E7D32.toInt())
            put(CalendarContract.Calendars.CALENDAR_ACCESS_LEVEL, CalendarContract.Calendars.CAL_ACCESS_OWNER)
            put(CalendarContract.Calendars.OWNER_ACCOUNT, "Plenty check")
            put(CalendarContract.Calendars.VISIBLE, 1)
            put(CalendarContract.Calendars.SYNC_EVENTS, 1)
        })!!)
        val start = java.time.LocalDate.now().plusDays(1).atTime(9, 30).atZone(java.time.ZoneId.systemDefault()).toInstant().toEpochMilli()
        c.contentResolver.insert(CalendarContract.Events.CONTENT_URI, android.content.ContentValues().apply {
            put(CalendarContract.Events.CALENDAR_ID, calId)
            put(CalendarContract.Events.TITLE, "Sam's dentist")
            put(CalendarContract.Events.DTSTART, start)
            put(CalendarContract.Events.DTEND, start + 3600_000L)
            put(CalendarContract.Events.EVENT_TIMEZONE, java.util.TimeZone.getDefault().id)
        })
    }

    companion object {
        const val ID = "screen-check-alarm"
        const val LOCKED_LABEL = "Sam's restart check"
    }
}
