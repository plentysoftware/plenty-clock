package org.plentysoftware.clock

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import androidx.core.app.NotificationCompat
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import java.time.DayOfWeek
import java.time.Instant
import java.time.LocalDate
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
     * What else decides whether an alarm rings: alarm groups turned off, every alarm paused until a day, and the
     * public holidays (for alarms that skip them).
     */
    data class Rules(val offGroups: Set<String> = emptySet(), val pausedUntil: LocalDate? = null, val holidays: Set<LocalDate> = emptySet()) {
        companion object {
            val NONE = Rules()
        }
    }

    /** The longest it looks ahead for a ring (paused for months, a date far off, holidays in a row). */
    private const val AHEAD_DAYS = 400

    /**
     * The next time [a] rings after [now] (ms), in [zone]. Days: 1 Monday … 7 Sunday; none rings once, at the next
     * hour:minute after it was set, or on its [ClockStore.Alarm.date]. Skipping (skipUntil) moves past that ring.
     * Null if it's off, its group is off, or (a date gone by) it won't ring again.
     */
    fun nextAt(a: ClockStore.Alarm, now: Long, zone: ZoneId = ZoneId.systemDefault(), rules: Rules = Rules.NONE): Long? {
        if (!a.on) return null
        if (a.group.isNotEmpty() && a.group in rules.offGroups) return null
        var from = maxOf(now, a.skipUntil)
        if (a.days.isEmpty()) from = maxOf(from, a.setAt)
        fun ok(day: LocalDate) = (rules.pausedUntil == null || !day.isBefore(rules.pausedUntil)) &&
            !(a.holidays && a.days.isNotEmpty() && day in rules.holidays)
        if (a.date.isNotEmpty()) {
            val day = try { LocalDate.parse(a.date) } catch (_: Exception) { return null }
            val at = day.atTime(a.hour, a.minute).atZone(zone).toInstant().toEpochMilli()
            return if (at > from && ok(day)) at else null
        }
        val start = ZonedDateTime.ofInstant(Instant.ofEpochMilli(from), zone)
        for (i in 0..AHEAD_DAYS) {
            val day = start.toLocalDate().plusDays(i.toLong())
            if (a.days.isNotEmpty() && day.dayOfWeek.value !in a.days) continue
            if (!ok(day)) continue
            val at = day.atTime(a.hour, a.minute).atZone(zone)
            if (at.toInstant().toEpochMilli() > from) return at.toInstant().toEpochMilli()
        }
        return null
    }

    /** The rules now: from the alarm list once unlocked, else from what was kept in device storage. */
    fun rules(c: Context): Rules {
        val known = Locked.prefs(c, "plenty_clock_set")
        val off = if (Locked.unlocked(c)) ClockStore.get(c).groups().filter { !it.on }.map { it.id }.toSet()
        else known.getStringSet("off_groups", emptySet())!!
        val paused = ClockPrefs(c).pausedUntil.takeIf { it.isNotEmpty() }?.let { try { LocalDate.parse(it) } catch (_: Exception) { null } }
            ?.takeIf { it.isAfter(LocalDate.now()) }
        return Rules(off, paused, Holidays.days(c))
    }

    /** The alarm that rings next, and when. */
    fun next(context: Context, now: Long = System.currentTimeMillis()): Pair<ClockStore.Alarm, Long>? {
        val r = rules(context)
        return ClockStore.get(context).alarms().mapNotNull { a -> nextAt(a, now, rules = r)?.let { a to it } }.minByOrNull { it.second }
    }

    /**
     * An alarm, from the list, or (the phone restarted and isn't unlocked yet) from its copy in device storage.
     */
    fun find(c: Context, id: String): ClockStore.Alarm? =
        if (Locked.unlocked(c)) ClockStore.get(c).alarm(id) else Locked.alarm(c, id)

    /**
     * Sets every alarm with Android again (after any change, a restart, or the time zone changing). After a restart,
     * before the phone is unlocked, from the alarms' copy in device storage (see Locked).
     */
    fun schedule(context: Context) {
        val c = context.applicationContext
        val am = c.getSystemService(AlarmManager::class.java)
        val now = System.currentTimeMillis()
        val unlocked = Locked.unlocked(c)
        val known = Locked.prefs(c, "plenty_clock_set")
        val wasSet = known.getStringSet("ids", emptySet())!!
        if (unlocked) missed(c, now)
        if (unlocked) {
            Holidays.refresh(c)
            known.edit().putStringSet("off_groups", ClockStore.get(c).groups().filter { !it.on }.map { it.id }.toSet()).apply()
            // a pause that's over is forgotten
            ClockPrefs(c).pausedUntil.takeIf { it.isNotEmpty() }?.let { d ->
                if (try { !LocalDate.parse(d).isAfter(LocalDate.now()) } catch (_: Exception) { true }) ClockPrefs(c).pausedUntil = ""
            }
        }
        val rules = rules(c)
        val alarms = if (unlocked) ClockStore.get(c).alarms() else Locked.alarms(c)
        // the copy for ringing before an unlock, kept current (also right after this version is installed)
        if (unlocked) Locked.saveCopy(c, alarms)
        val nowSet = HashSet<String>()
        val times = known.edit()
        val upcoming = ArrayList<Pair<ClockStore.Alarm, Long>>()
        for (a in alarms) {
            val at = nextAt(a, now, rules = rules) ?: continue
            upcoming.add(a to at)
            nowSet.add(a.id)
            times.putLong(AT + a.id, at)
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
        (wasSet - nowSet).forEach { am.cancel(ring(c, it)); times.remove(AT + it) }
        times.putStringSet("ids", nowSet).apply()
        Snooze.reschedule(c)
        // the notices before each alarm (upcoming, bedtime, wake-up lights), the widgets and the tile
        if (unlocked) {
            Reminders.schedule(c, upcoming, alarms.map { it.id })
            ClockWidgets.update(c)
        }
    }

    /** Each alarm's next ring time as last set with Android ("at_<id>"), to see if one was missed. */
    private const val AT = "at_"

    /** An alarm a little late isn't missed (Android hands it over in a moment); one long gone isn't news. */
    private const val GRACE = 5 * 60_000L
    private const val WINDOW = 12 * 3600_000L
    const val MISSED_CHANNEL = "missed"

    /**
     * Alarms whose time went by without ringing: the phone was off, or restarting, at the time (Android forgets
     * alarms when it restarts; they're set again when it starts). Each gets a "Missed alarm" note, and a one-off
     * alarm is turned off, as if it had rung, instead of quietly moving to tomorrow.
     */
    private fun missed(c: Context, now: Long) {
        val known = Locked.prefs(c, "plenty_clock_set")
        val store = ClockStore.get(c)
        for (a in store.alarms()) {
            val at = known.getLong(AT + a.id, 0)
            if (at == 0L || at > now - GRACE) continue
            known.edit().remove(AT + a.id).apply()
            if (at < now - WINDOW || !a.on || Ringing.now?.second == a.id) continue
            notifyMissed(c, a, at)
            if (a.days.isEmpty()) store.put(a.copy(on = false, skipUntil = 0, date = ""))
        }
    }

    /** An alarm that rang with nobody stopping it (it went quiet by itself, with no snoozes left). */
    fun rangOut(c: Context, id: String) {
        val a = find(c, id) ?: return
        try {
            notifyMissed(c, a, System.currentTimeMillis(), rangOut = true)
        } catch (_: Exception) {
        }
    }

    private fun notifyMissed(c: Context, a: ClockStore.Alarm, at: Long, rangOut: Boolean = false) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(MISSED_CHANNEL, c.getString(R.string.clk_channel_missed), NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(c, 3, Intent(c, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.ALARMS), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val name = a.label.ifBlank { c.getString(R.string.clk_alarm) }
        val time = ClockFormat.time(c, java.util.Date(at))
        val n = NotificationCompat.Builder(c, MISSED_CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(c.getString(R.string.clk_missed_title))
            .setContentText(c.getString(if (rangOut) R.string.clk_rang_out_text else R.string.clk_missed_text, name, time))
            .setStyle(NotificationCompat.BigTextStyle().bigText(c.getString(if (rangOut) R.string.clk_rang_out_text else R.string.clk_missed_text, name, time)))
            .setContentIntent(open)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .build()
        try {
            nm.notify(7100 + (a.id.hashCode() and 0x3FF), n)
        } catch (_: SecurityException) {
        }
    }

    fun ring(c: Context, id: String): PendingIntent = PendingIntent.getBroadcast(
        c, id.hashCode(), Intent(c, AlarmReceiver::class.java).setAction(ACTION_RING).putExtra(EXTRA_ID, id),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    /** After a one-off alarm rings it turns itself off; a repeating one sets its next ring. */
    fun rang(context: Context, id: String) {
        if (!Locked.unlocked(context)) {
            // rang before the phone was unlocked: a one-off is off (in the list too, once unlocked)
            val a = Locked.alarm(context, id) ?: return
            if (a.days.isEmpty()) Locked.rangOnce(context, id)
            schedule(context)
            return
        }
        val store = ClockStore.get(context)
        val a = store.alarm(id) ?: return
        val after = a.copy(on = if (a.days.isEmpty()) false else a.on, skipUntil = 0)
        if (after != a) store.put(after)
        Reminders.clearUpcoming(context, id)
        HomeAssistant.alarmEvent(context, "rang", a)
        HomeAssistant.alarmScene(context, a)
        schedule(context)
    }

    // ---------------------------------------------------------------- words

    /** "Mon to Fri", "Weekends", "Every day", "Mon, Wed", or "Once" / "Tomorrow". */
    fun daysText(context: Context, a: ClockStore.Alarm, now: Long = System.currentTimeMillis()): String {
        val d = a.days
        return when {
            d.isEmpty() && a.date.isNotEmpty() -> try {
                val day = LocalDate.parse(a.date)
                android.text.format.DateFormat.format(android.text.format.DateFormat.getBestDateTimePattern(Locale.getDefault(), "EEEdMMMyyyy"),
                    java.util.Date.from(day.atStartOfDay(ZoneId.systemDefault()).toInstant())).toString()
            } catch (_: Exception) {
                context.getString(R.string.clk_once)
            }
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
    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_snooze")

    fun snooze(c: Context, id: String, minutes: Int) {
        val at = System.currentTimeMillis() + minutes * 60_000L
        prefs(c).edit().putLong(id, at).putInt(COUNT + id, count(c, id) + 1).apply()
        set(c, id, at)
    }

    /** Snoozes so far for this ring. */
    fun count(c: Context, id: String) = prefs(c).getInt(COUNT + id, 0)
    fun clearCount(c: Context, id: String) = prefs(c).edit().remove(COUNT + id).apply()
    private const val COUNT = "n_"

    fun until(c: Context, id: String): Long = prefs(c).getLong(id, 0).takeIf { it > System.currentTimeMillis() } ?: 0

    fun cancel(c: Context, id: String) {
        prefs(c).edit().remove(id).apply()
        c.getSystemService(AlarmManager::class.java).cancel(pending(c, id))
    }

    fun reschedule(c: Context) {
        val now = System.currentTimeMillis()
        prefs(c).all.forEach { (id, v) ->
            if (id.startsWith(COUNT)) return@forEach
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
        // unlocked: the app's whole start (it may have started while locked)
        if (Locked.unlocked(context)) ClockApp.ensureStarted(context)
        when (intent.action) {
            Alarms.ACTION_RING -> {
                val id = intent.getStringExtra(Alarms.EXTRA_ID) ?: return
                val snoozed = intent.getBooleanExtra("snoozed", false)
                if (snoozed) Snooze.cancel(context, id)
                Ringing.start(context, Ringing.ALARM, id, snoozed = snoozed)
            }
            Timers.ACTION_DONE -> {
                val id = intent.getStringExtra(Alarms.EXTRA_ID) ?: return
                Ringing.start(context, Ringing.TIMER, id)
            }
            else -> {
                // restarted (LOCKED_BOOT_COMPLETED before the first unlock: from device storage), updated, unlocked,
                // or the time or time zone changed
                Alarms.schedule(context)
                Timers.reschedule(context)
            }
        }
    }
}

/** City names for time zones: "Australia/Brisbane" is Brisbane. */
object Zones {
    fun cityName(zone: String) = zone.substringAfterLast('/').replace('_', ' ')

    /** A time zone this phone knows (one from a newer phone, a backup or a typo isn't). */
    fun known(zone: String) = try {
        ZoneId.of(zone)
        true
    } catch (_: Exception) {
        false
    }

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
