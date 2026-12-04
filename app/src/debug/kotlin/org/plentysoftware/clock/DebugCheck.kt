package org.plentysoftware.clock

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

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
            "true_black" -> org.plentysoftware.theme.PlentyTheme.setTrueBlack(context, intent.getBooleanExtra("on", true))
        }
    }

    companion object {
        const val ID = "screen-check-alarm"
        const val LOCKED_LABEL = "Sam's restart check"
    }
}
