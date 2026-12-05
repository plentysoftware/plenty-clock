package org.plentysoftware.clock

import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.SystemClock
import androidx.core.app.NotificationCompat
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/**
 * Timers that are running or paused (on this phone only), and the stopwatch. A running timer is set with
 * Android to ring at its end, so it rings even if the app is closed. While any run, a notification counts down.
 */
object Timers {
    const val ACTION_DONE = "org.plentysoftware.clock.TIMER_DONE"
    private const val NOTE_ID = 7001
    const val CHANNEL = "timers"

    /** [endsAt]: wall-clock ms it ends while running; [left]: ms left while paused. */
    data class Running(
        val id: String = UUID.randomUUID().toString(), val label: String, val total: Long, val endsAt: Long, val left: Long, val running: Boolean,
        /** Starts again by itself each time it rings. */
        val repeat: Boolean = false,
        /** Its own sound ("" Settings' timer sound). */
        val sound: String = "",
        /** How many times a repeating timer has rung. */
        val rounds: Int = 0,
    )

    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_timers")
    private val listeners = ArrayList<() -> Unit>()
    fun onChange(l: () -> Unit) = synchronized(listeners) { listeners.add(l) }
    fun removeListener(l: () -> Unit) = synchronized(listeners) { listeners.remove(l) }

    fun all(c: Context): List<Running> = try {
        val a = JSONArray(prefs(c).getString("list", "[]"))
        (0 until a.length()).map { i ->
            val o = a.getJSONObject(i)
            Running(o.getString("id"), o.optString("label"), o.getLong("total"), o.optLong("endsAt"), o.optLong("left"), o.optBoolean("running"),
                o.optBoolean("repeat"), o.optString("sound"), o.optInt("rounds"))
        }
    } catch (_: Exception) {
        emptyList()
    }

    fun get(c: Context, id: String) = all(c).firstOrNull { it.id == id }

    private fun write(c: Context, list: List<Running>) {
        prefs(c).edit().putString("list", JSONArray(list.map {
            JSONObject().put("id", it.id).put("label", it.label).put("total", it.total).put("endsAt", it.endsAt).put("left", it.left).put("running", it.running)
                .put("repeat", it.repeat).put("sound", it.sound).put("rounds", it.rounds)
        }).toString()).apply()
    }

    private fun save(c: Context, list: List<Running>) {
        write(c, list)
        reschedule(c)
        synchronized(listeners) { listeners.toList() }.forEach { it() }
    }

    fun leftNow(t: Running, now: Long = System.currentTimeMillis()) = if (t.running) (t.endsAt - now).coerceAtLeast(0) else t.left

    fun start(c: Context, seconds: Int, label: String, repeat: Boolean = false, sound: String = "") {
        val ms = seconds * 1000L
        save(c, all(c) + Running(label = label, total = ms, endsAt = System.currentTimeMillis() + ms, left = ms, running = true, repeat = repeat, sound = sound))
    }

    /** A repeating timer rang: its next round starts now. */
    fun again(c: Context, id: String) = change(c, id) { it.copy(running = true, endsAt = System.currentTimeMillis() + it.total, left = it.total, rounds = it.rounds + 1) }

    /** Repeating on or off for a timer that's already going. */
    fun setRepeat(c: Context, id: String, on: Boolean) = change(c, id) { it.copy(repeat = on) }

    fun pause(c: Context, id: String) = change(c, id) { it.copy(running = false, left = leftNow(it)) }
    fun resume(c: Context, id: String) = change(c, id) { it.copy(running = true, endsAt = System.currentTimeMillis() + it.left) }
    fun addMinute(c: Context, id: String) = change(c, id) {
        if (it.running) it.copy(endsAt = maxOf(it.endsAt, System.currentTimeMillis()) + 60_000, total = it.total + 60_000)
        else it.copy(left = it.left + 60_000, total = it.total + 60_000)
    }
    fun reset(c: Context, id: String) = change(c, id) { it.copy(running = false, left = it.total) }
    fun remove(c: Context, id: String) {
        c.getSystemService(AlarmManager::class.java).cancel(pending(c, id))
        save(c, all(c).filterNot { it.id == id })
    }

    private fun change(c: Context, id: String, f: (Running) -> Running) = save(c, all(c).map { if (it.id == id) f(it) else it })

    /** Rang: kept on the list, stopped at 0, so it can be restarted. */
    fun finished(c: Context, id: String) = change(c, id) { it.copy(running = false, left = 0) }

    /** A timer that ended this long ago without ringing (the phone was off) still rings; older ones just stop. */
    private const val LATE = 10 * 60_000L

    /**
     * Sets each running timer's end with Android, and shows or clears the countdown notification. A running timer
     * whose end went by without ringing (the phone was off or restarting) rings now if it ended in the last few
     * minutes, or is stopped at 0 if it's older, so it doesn't count "running" at 0 for ever.
     */
    fun reschedule(c: Context) {
        val am = c.getSystemService(AlarmManager::class.java)
        val now = System.currentTimeMillis()
        var list = all(c)
        val stale = list.filter { it.running && it.endsAt <= now - LATE && Ringing.now != Ringing.TIMER to it.id }
        if (stale.isNotEmpty()) {
            val ids = stale.map { it.id }.toSet()
            list = list.map { if (it.id in ids) it.copy(running = false, left = 0) else it }
            write(c, list)
        }
        list.forEach { t ->
            if (t.running && Ringing.now != Ringing.TIMER to t.id) {
                // a time gone by rings straight away
                val at = maxOf(t.endsAt, now)
                try {
                    if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, t.id))
                    else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, t.id))
                } catch (_: SecurityException) {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, t.id))
                }
            } else {
                am.cancel(pending(c, t.id))
            }
        }
        notifyRunning(c, list.filter { it.running && it.endsAt > now })
    }

    private fun pending(c: Context, id: String): PendingIntent = PendingIntent.getBroadcast(
        c, ("timer" + id).hashCode(), Intent(c, AlarmReceiver::class.java).setAction(ACTION_DONE).putExtra(Alarms.EXTRA_ID, id),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    fun channel(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CHANNEL, c.getString(R.string.clk_channel_timers), NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) })
    }

    private fun notifyRunning(c: Context, running: List<Running>) {
        val nm = c.getSystemService(NotificationManager::class.java)
        if (running.isEmpty()) {
            nm.cancel(NOTE_ID)
            return
        }
        channel(c)
        val first = running.minBy { it.endsAt }
        val open = PendingIntent.getActivity(c, 1, Intent(c, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.TIMER), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val title = first.label.ifEmpty { c.getString(R.string.clk_timer) }
        val n = NotificationCompat.Builder(c, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(if (running.size > 1) c.getString(R.string.clk_timers_running, running.size) else title)
            .setContentText(if (running.size > 1) title else c.getString(R.string.clk_timer_running))
            .setUsesChronometer(true)
            .setChronometerCountDown(true)
            .setWhen(first.endsAt)
            .setShowWhen(true)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setContentIntent(open)
            .setCategory(NotificationCompat.CATEGORY_STOPWATCH)
            .build()
        try {
            nm.notify(NOTE_ID, n)
        } catch (_: SecurityException) {
        }
    }
}

/** The stopwatch: keeps going when the app is closed (it's only a start time). */
object Stopwatch {
    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_stopwatch")

    /** Elapsed-realtime when it was started (0: stopped), and time from before the last pause. */
    fun startedAt(c: Context) = prefs(c).getLong("started", 0)
    fun before(c: Context) = prefs(c).getLong("before", 0)
    fun running(c: Context) = startedAt(c) != 0L
    fun elapsed(c: Context): Long = before(c) + if (running(c)) SystemClock.elapsedRealtime() - startedAt(c) else 0

    fun laps(c: Context): List<Long> = prefs(c).getString("laps", "")!!.split(',').mapNotNull { it.toLongOrNull() }

    fun start(c: Context) {
        if (!running(c)) prefs(c).edit().putLong("started", SystemClock.elapsedRealtime()).apply()
    }

    fun pause(c: Context) {
        if (running(c)) prefs(c).edit().putLong("before", elapsed(c)).putLong("started", 0).apply()
    }

    fun lap(c: Context) {
        if (!running(c)) return
        prefs(c).edit().putString("laps", (laps(c) + elapsed(c)).joinToString(",")).apply()
    }

    fun reset(c: Context) = prefs(c).edit().clear().apply()

    /** 1:02.35, or 1:02:03.4 past an hour. */
    fun format(ms: Long): String {
        val h = ms / 3_600_000
        val m = (ms / 60_000) % 60
        val s = (ms / 1000) % 60
        val cs = (ms / 10) % 100
        return if (h > 0) "%d:%02d:%02d.%d".format(h, m, s, cs / 10) else "%d:%02d.%02d".format(m, s, cs)
    }
}
