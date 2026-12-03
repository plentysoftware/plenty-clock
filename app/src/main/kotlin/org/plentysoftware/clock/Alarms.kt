package org.plentysoftware.clock

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import java.time.DayOfWeek
import java.time.Instant
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.TextStyle
import java.util.Locale

/**
 * When alarms ring, and setting them with Android. Every alarm uses Android's own alarm clock (setAlarmClock):
 * it rings exactly on time even in battery saver, and Android shows the next one in the status bar.
 * Only the next ring of each alarm is set; when it rings, the one after is set.
 */
object Alarms {
    const val ACTION_RING = "org.plentysoftware.clock.RING"
    const val EXTRA_ID = "id"

    /**
     * The next time [a] rings after [now] (ms), in [zone]. Days: 1 Monday … 7 Sunday; none rings once, at the next
     * hour:minute after it was set. Skipping (skipUntil) moves past that ring. Null if it's off.
     */
    fun nextAt(a: ClockStore.Alarm, now: Long, zone: ZoneId = ZoneId.systemDefault()): Long? {
        if (!a.on) return null
        var from = maxOf(now, a.skipUntil)
        if (a.days.isEmpty()) from = maxOf(from, a.setAt)
        val start = ZonedDateTime.ofInstant(Instant.ofEpochMilli(from), zone)
        for (i in 0..7) {
            val day = start.toLocalDate().plusDays(i.toLong())
            if (a.days.isNotEmpty() && day.dayOfWeek.value !in a.days) continue
            val at = day.atTime(a.hour, a.minute).atZone(zone)
            if (at.toInstant().toEpochMilli() > from) return at.toInstant().toEpochMilli()
        }
        return null
    }

    /** The alarm that rings next, and when. */
    fun next(context: Context, now: Long = System.currentTimeMillis()): Pair<ClockStore.Alarm, Long>? =
        ClockStore.get(context).alarms().mapNotNull { a -> nextAt(a, now)?.let { a to it } }.minByOrNull { it.second }

    /** Sets every alarm with Android again (after any change, a restart, or the time zone changing). */
    fun schedule(context: Context) {
        val c = context.applicationContext
        val am = c.getSystemService(AlarmManager::class.java)
        val now = System.currentTimeMillis()
        val store = ClockStore.get(c)
        val known = c.getSharedPreferences("plenty_clock_set", Context.MODE_PRIVATE)
        val wasSet = known.getStringSet("ids", emptySet())!!
        val nowSet = HashSet<String>()
        for (a in store.alarms()) {
            val at = nextAt(a, now) ?: continue
            nowSet.add(a.id)
            val show = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
            try {
                if (Build.VERSION.SDK_INT >= 31 && !am.canScheduleExactAlarms()) {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, ring(c, a.id))
                } else {
                    am.setAlarmClock(AlarmManager.AlarmClockInfo(at, show), ring(c, a.id))
                }
            } catch (_: SecurityException) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, ring(c, a.id))
            }
        }
        // alarms deleted or turned off
        (wasSet - nowSet).forEach { am.cancel(ring(c, it)) }
        known.edit().putStringSet("ids", nowSet).apply()
        Snooze.reschedule(c)
    }

    fun ring(c: Context, id: String): PendingIntent = PendingIntent.getBroadcast(
        c, id.hashCode(), Intent(c, AlarmReceiver::class.java).setAction(ACTION_RING).putExtra(EXTRA_ID, id),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** After a one-off alarm rings it turns itself off; a repeating one sets its next ring. */
    fun rang(context: Context, id: String) {
        val store = ClockStore.get(context)
        val a = store.alarm(id) ?: return
        val after = a.copy(on = if (a.days.isEmpty()) false else a.on, skipUntil = 0)
        if (after != a) store.put(after)
        schedule(context)
    }

    // ---------------------------------------------------------------- words

    /** "Mon to Fri", "Weekends", "Every day", "Mon, Wed", or "Once" / "Tomorrow". */
    fun daysText(context: Context, a: ClockStore.Alarm, now: Long = System.currentTimeMillis()): String {
        val d = a.days
        return when {
            d.isEmpty() -> {
                val at = nextAt(a.copy(on = true), now) ?: return context.getString(R.string.clk_once)
                val today = ZonedDateTime.now().toLocalDate()
                val day = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
                when (day) {
                    today -> context.getString(R.string.clk_today)
                    today.plusDays(1) -> context.getString(R.string.clk_tomorrow)
                    else -> day.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.getDefault())
                }
            }
            d.size == 7 -> context.getString(R.string.clk_every_day)
            d == setOf(1, 2, 3, 4, 5) -> context.getString(R.string.clk_weekdays)
            d == setOf(6, 7) -> context.getString(R.string.clk_weekends)
            else -> d.sorted().joinToString(", ") { DayOfWeek.of(it).getDisplayName(TextStyle.SHORT, Locale.getDefault()) }
        }
    }

    /** "In 7 h 22 min" until [at]. */
    fun untilText(context: Context, at: Long, now: Long = System.currentTimeMillis()): String {
        val mins = ((at - now + 59_999) / 60_000).coerceAtLeast(0)
        val d = mins / (24 * 60)
        val h = (mins % (24 * 60)) / 60
        val m = mins % 60
        return when {
            d > 0 -> context.getString(R.string.clk_in_dh, d, h)
            h > 0 -> context.getString(R.string.clk_in_hm, h, m)
            else -> context.getString(R.string.clk_in_m, m)
        }
    }
}

/** Snoozed alarms: when each rings again. Kept on this phone only. */
object Snooze {
    private fun prefs(c: Context) = c.getSharedPreferences("plenty_clock_snooze", Context.MODE_PRIVATE)

    fun snooze(c: Context, id: String, minutes: Int) {
        val at = System.currentTimeMillis() + minutes * 60_000L
        prefs(c).edit().putLong(id, at).apply()
        set(c, id, at)
    }

    fun until(c: Context, id: String): Long = prefs(c).getLong(id, 0).takeIf { it > System.currentTimeMillis() } ?: 0

    fun cancel(c: Context, id: String) {
        prefs(c).edit().remove(id).apply()
        c.getSystemService(AlarmManager::class.java).cancel(pending(c, id))
    }

    fun reschedule(c: Context) {
        val now = System.currentTimeMillis()
        prefs(c).all.forEach { (id, v) ->
            val at = v as? Long ?: return@forEach
            if (at > now) set(c, id, at) else prefs(c).edit().remove(id).apply()
        }
    }

    private fun set(c: Context, id: String, at: Long) {
        val am = c.getSystemService(AlarmManager::class.java)
        val show = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        try {
            am.setAlarmClock(AlarmManager.AlarmClockInfo(at, show), pending(c, id))
        } catch (_: SecurityException) {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, id))
        }
    }

    private fun pending(c: Context, id: String): PendingIntent = PendingIntent.getBroadcast(
        c, ("snooze" + id).hashCode(), Intent(c, AlarmReceiver::class.java).setAction(Alarms.ACTION_RING).putExtra(Alarms.EXTRA_ID, id).putExtra("snoozed", true),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )
}

/** Rings an alarm or a timer (starts the ringing service), and sets everything again after a restart. */
class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            Alarms.ACTION_RING -> {
                val id = intent.getStringExtra(Alarms.EXTRA_ID) ?: return
                if (intent.getBooleanExtra("snoozed", false)) Snooze.cancel(context, id)
                Ringing.start(context, Ringing.ALARM, id)
            }
            Timers.ACTION_DONE -> {
                val id = intent.getStringExtra(Alarms.EXTRA_ID) ?: return
                Ringing.start(context, Ringing.TIMER, id)
            }
            else -> {
                // restarted, updated, or the time or time zone changed
                Alarms.schedule(context)
                Timers.reschedule(context)
            }
        }
    }
}

/** City names for time zones: "Australia/Brisbane" is Brisbane. */
object Zones {
    fun cityName(zone: String) = zone.substringAfterLast('/').replace('_', ' ')

    /** Every place with its own time zone, by city, for the add-a-city list. */
    fun all(): List<Pair<String, String>> = ZoneId.getAvailableZoneIds()
        .filter { it.contains('/') && !it.startsWith("Etc/") && !it.startsWith("SystemV/") && it.first().isUpperCase() }
        .map { it to cityName(it) }
        .sortedBy { it.second }

    /** "+1 h", "−10 h", "+5 h 30 min", "Same time", against this phone. */
    fun offsetText(context: Context, zone: String, now: Long = System.currentTimeMillis()): String {
        val here = ZoneId.systemDefault().rules.getOffset(Instant.ofEpochMilli(now)).totalSeconds
        val there = ZoneId.of(zone).rules.getOffset(Instant.ofEpochMilli(now)).totalSeconds
        val diff = (there - here) / 60
        if (diff == 0) return context.getString(R.string.clk_same_time)
        val h = kotlin.math.abs(diff) / 60
        val m = kotlin.math.abs(diff) % 60
        val amount = if (m == 0) context.getString(R.string.clk_hours, h) else context.getString(R.string.clk_hours_minutes, h, m)
        return context.getString(if (diff > 0) R.string.clk_ahead else R.string.clk_behind, amount)
    }

    /** "Today", "Tomorrow" or "Yesterday" there, compared with here. */
    fun dayText(context: Context, zone: String, now: Long = System.currentTimeMillis()): String {
        val here = Instant.ofEpochMilli(now).atZone(ZoneId.systemDefault()).toLocalDate()
        val there = Instant.ofEpochMilli(now).atZone(ZoneId.of(zone)).toLocalDate()
        return context.getString(
            when {
                there.isAfter(here) -> R.string.clk_tomorrow
                there.isBefore(here) -> R.string.clk_yesterday
                else -> R.string.clk_today
            }
        )
    }
}
