package org.plentysoftware.clock

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.app.NotificationCompat
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import java.util.Date

/**
 * The notices that come before an alarm, each set with Android for the alarm's next ring:
 * - Upcoming alarm: a while before it (Settings), with "Turn off this time" (a one-off turns off; a repeating one
 *   skips just this ring).
 * - Bedtime: for wake-up alarms, a reminder before bedtime (the alarm's sleep goal back from its time).
 * - Wake-up lights and the weather: Home Assistant's lights start a few minutes early, and the morning read-out's
 *   weather is fetched ahead, so it's ready when you stop the alarm.
 */
object Reminders {
    const val ACTION_UPCOMING = "org.plentysoftware.clock.UPCOMING"
    const val ACTION_BEDTIME = "org.plentysoftware.clock.BEDTIME"
    const val ACTION_EARLY = "org.plentysoftware.clock.EARLY"
    const val ACTION_DISMISS = "org.plentysoftware.clock.DISMISS_NEXT"
    const val CHANNEL_UPCOMING = "upcoming"
    const val CHANNEL_BEDTIME = "bedtime"
    private const val KINDS = 3

    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_reminders")

    /** Sets (or clears) each alarm's notices for its next ring. [all]: every alarm id (to clear the ones off now). */
    fun schedule(c: Context, next: List<Pair<ClockStore.Alarm, Long>>, all: List<String>) {
        val am = c.getSystemService(AlarmManager::class.java)
        val prefs = ClockPrefs(c)
        val now = System.currentTimeMillis()
        val p = prefs(c)
        val was = p.getStringSet("ids", emptySet())!!
        val set = HashSet<String>()
        val byId = next.associateBy { it.first.id }
        for (id in (all + was).toSet()) {
            val pair = byId[id]
            for (k in 0 until KINDS) {
                val at = pair?.let { (a, ring) -> whenFor(c, prefs, k, a, ring) }?.takeIf { it > now }
                val pi = pending(c, k, id, pair?.second ?: 0)
                if (at == null) {
                    am.cancel(pi)
                    continue
                }
                set.add(id)
                try {
                    if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
                    else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
                } catch (_: SecurityException) {
                    am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
                }
            }
        }
        p.edit().putStringSet("ids", set).apply()
        // an upcoming notice for an alarm that's now off (or moved) goes
        for (id in was - set) clearUpcoming(c, id)
    }

    /** When notice [kind] goes off before [a] rings at [ring], or null for none. */
    private fun whenFor(c: Context, prefs: ClockPrefs, kind: Int, a: ClockStore.Alarm, ring: Long): Long? = when (kind) {
        0 -> prefs.upcoming.takeIf { it > 0 }?.let { ring - it * 60_000L }
        1 -> if (a.type == ClockStore.WAKE && a.bedtime) ring - (a.sleepMinutes + prefs.bedtimeLead) * 60_000L else null
        else -> {
            val lights = a.lights && HomeAssistant.lightsReady(c)
            val readout = Readout.wanted(c, a) && prefs.readoutWeather
            when {
                lights -> ring - prefs.haLead.coerceIn(1, 120) * 60_000L
                readout -> ring - 20 * 60_000L
                else -> null
            }
        }
    }

    private fun pending(c: Context, kind: Int, id: String, ring: Long): PendingIntent {
        val action = when (kind) {
            0 -> ACTION_UPCOMING
            1 -> ACTION_BEDTIME
            else -> ACTION_EARLY
        }
        return PendingIntent.getBroadcast(
            c, (action + id).hashCode(),
            Intent(c, ExtrasReceiver::class.java).setAction(action).putExtra(Alarms.EXTRA_ID, id).putExtra("at", ring),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }

    private fun noteId(id: String, kind: Int) = 7300 + kind * 1000 + (id.hashCode() and 0x3FF)

    fun clearUpcoming(c: Context, id: String) {
        try {
            c.getSystemService(NotificationManager::class.java).cancel(noteId(id, 0))
        } catch (_: Exception) {
        }
    }

    private fun channels(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CHANNEL_UPCOMING, c.getString(R.string.clk_channel_upcoming), NotificationManager.IMPORTANCE_LOW))
        nm.createNotificationChannel(NotificationChannel(CHANNEL_BEDTIME, c.getString(R.string.clk_channel_bedtime), NotificationManager.IMPORTANCE_DEFAULT))
    }

    fun upcoming(c: Context, id: String, at: Long) {
        val a = ClockStore.get(c).alarm(id) ?: return
        channels(c)
        val time = android.text.format.DateFormat.getTimeFormat(c).format(Date(at))
        val name = a.label.ifBlank { c.getString(R.string.clk_alarm) }
        val dismiss = PendingIntent.getBroadcast(
            c, (ACTION_DISMISS + id).hashCode(),
            Intent(c, ExtrasReceiver::class.java).setAction(ACTION_DISMISS).putExtra(Alarms.EXTRA_ID, id).putExtra("at", at),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val open = PendingIntent.getActivity(c, 5, Intent(c, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.ALARMS), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(c, CHANNEL_UPCOMING)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(c.getString(R.string.clk_upcoming_title, time))
            .setContentText(name)
            .setContentIntent(open)
            .addAction(0, c.getString(R.string.clk_turn_off_this_time), dismiss)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setTimeoutAfter(maxOf(60_000L, at - System.currentTimeMillis()))
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .build()
        notify(c, noteId(id, 0), n)
    }

    /** "Turn off this time": a one-off is turned off; a repeating one skips this ring only. */
    fun dismiss(c: Context, id: String, at: Long) {
        val store = ClockStore.get(c)
        val a = store.alarm(id) ?: return
        if (a.days.isEmpty()) store.put(a.copy(on = false, skipUntil = 0)) else store.put(a.copy(skipUntil = at))
        clearUpcoming(c, id)
        Snooze.cancel(c, id)
    }

    fun bedtime(c: Context, id: String, at: Long) {
        val a = ClockStore.get(c).alarm(id) ?: return
        channels(c)
        val f = android.text.format.DateFormat.getTimeFormat(c)
        val bed = at - a.sleepMinutes * 60_000L
        val n = NotificationCompat.Builder(c, CHANNEL_BEDTIME)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(c.getString(R.string.clk_bedtime_title, f.format(Date(bed))))
            .setContentText(c.getString(R.string.clk_bedtime_text, Sleep.hoursText(c, a.sleepMinutes), f.format(Date(at))))
            .setStyle(NotificationCompat.BigTextStyle().bigText(c.getString(R.string.clk_bedtime_text, Sleep.hoursText(c, a.sleepMinutes), f.format(Date(at)))))
            .setContentIntent(PendingIntent.getActivity(c, 6, Intent(c, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
            .setAutoCancel(true)
            .setTimeoutAfter(maxOf(60_000L, bed - System.currentTimeMillis() + 3600_000L))
            .setCategory(NotificationCompat.CATEGORY_REMINDER)
            .build()
        notify(c, noteId(id, 1), n)
    }

    private fun notify(c: Context, id: Int, n: Notification) {
        try {
            c.getSystemService(NotificationManager::class.java).notify(id, n)
        } catch (_: SecurityException) {
        }
    }
}

/**
 * "Are you awake?" (Settings, Waking up): a few minutes after an alarm is stopped, Clock asks you to tap. With no
 * answer within a minute, the alarm rings again. At most three times for one alarm.
 */
object AwakeCheck {
    const val ACTION_ASK = "org.plentysoftware.clock.AWAKE_ASK"
    const val ACTION_TIMEOUT = "org.plentysoftware.clock.AWAKE_TIMEOUT"
    const val ACTION_YES = "org.plentysoftware.clock.AWAKE_YES"
    private const val NOTE = 7250
    const val ANSWER_MS = 60_000L
    private const val MOST = 3

    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_awake")

    fun wanted(c: Context, a: ClockStore.Alarm) = when (a.awake) {
        "on" -> true
        "off" -> false
        else -> ClockPrefs(c).awakeCheck
    }

    /** An alarm was stopped: the check, a few minutes from now (unless it's asked enough times already). */
    fun afterStop(c: Context, a: ClockStore.Alarm) {
        if (!wanted(c, a)) return
        val n = prefs(c).getInt("n_" + a.id, 0)
        if (n >= MOST) {
            prefs(c).edit().remove("n_" + a.id).apply()
            return
        }
        prefs(c).edit().putInt("n_" + a.id, n + 1).apply()
        set(c, ACTION_ASK, a.id, System.currentTimeMillis() + ClockPrefs(c).awakeMinutes.coerceIn(1, 30) * 60_000L)
    }

    fun ask(c: Context, id: String) {
        val name = Alarms.find(c, id)?.label?.ifBlank { null } ?: c.getString(R.string.clk_alarm)
        Ringing.channel(c)
        val screen = PendingIntent.getActivity(
            c, 21, Intent(c, AwakeActivity::class.java).putExtra(Alarms.EXTRA_ID, id).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val yes = PendingIntent.getBroadcast(
            c, 22, Intent(c, ExtrasReceiver::class.java).setAction(ACTION_YES).putExtra(Alarms.EXTRA_ID, id),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val n = NotificationCompat.Builder(c, Ringing.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(c.getString(R.string.clk_awake_title))
            .setContentText(c.getString(R.string.clk_awake_text, name))
            .setPriority(NotificationCompat.PRIORITY_MAX)
            .setCategory(NotificationCompat.CATEGORY_ALARM)
            .setFullScreenIntent(screen, true)
            .setContentIntent(screen)
            .addAction(0, c.getString(R.string.clk_im_awake), yes)
            .setTimeoutAfter(ANSWER_MS)
            .build()
        try {
            c.getSystemService(NotificationManager::class.java).notify(NOTE, n)
        } catch (_: SecurityException) {
        }
        beep(c)
        set(c, ACTION_TIMEOUT, id, System.currentTimeMillis() + ANSWER_MS)
    }

    /** A short soft beep, so the question is noticed. */
    private fun beep(c: Context) {
        try {
            val tg = android.media.ToneGenerator(android.media.AudioManager.STREAM_ALARM, 60)
            tg.startTone(android.media.ToneGenerator.TONE_PROP_BEEP2, 400)
            android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ tg.release() }, 800)
        } catch (_: Exception) {
        }
    }

    fun yes(c: Context, id: String) {
        cancel(c, ACTION_TIMEOUT, id)
        prefs(c).edit().remove("n_$id").apply()
        try {
            c.getSystemService(NotificationManager::class.java).cancel(NOTE)
        } catch (_: Exception) {
        }
    }

    /** No answer: it rings again. */
    fun timeout(c: Context, id: String) {
        try {
            c.getSystemService(NotificationManager::class.java).cancel(NOTE)
        } catch (_: Exception) {
        }
        if (Alarms.find(c, id) != null) Ringing.start(c, Ringing.ALARM, id, again = true)
    }

    private fun pending(c: Context, action: String, id: String) = PendingIntent.getBroadcast(
        c, (action + id).hashCode(), Intent(c, ExtrasReceiver::class.java).setAction(action).putExtra(Alarms.EXTRA_ID, id),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    private fun set(c: Context, action: String, id: String, at: Long) {
        val am = c.getSystemService(AlarmManager::class.java)
        try {
            if (Build.VERSION.SDK_INT < 31 || am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, action, id))
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, action, id))
        } catch (_: SecurityException) {
            am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending(c, action, id))
        }
    }

    private fun cancel(c: Context, action: String, id: String) = c.getSystemService(AlarmManager::class.java).cancel(pending(c, action, id))
}

/** The notices before and after alarms (see [Reminders], [AwakeCheck]), and Home Assistant's early start. */
class ExtrasReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (!Locked.unlocked(context)) return
        ClockApp.ensureStarted(context)
        val id = intent.getStringExtra(Alarms.EXTRA_ID) ?: return
        val at = intent.getLongExtra("at", 0)
        when (intent.action) {
            Reminders.ACTION_UPCOMING -> Reminders.upcoming(context, id, at)
            Reminders.ACTION_BEDTIME -> Reminders.bedtime(context, id, at)
            Reminders.ACTION_DISMISS -> Reminders.dismiss(context, id, at)
            Reminders.ACTION_EARLY -> {
                val a = ClockStore.get(context).alarm(id) ?: return
                val done = goAsync()
                Thread {
                    try {
                        if (a.lights) HomeAssistant.wakeLights(context, a)
                        if (Readout.wanted(context, a)) Readout.fetchWeather(context)
                    } catch (_: Exception) {
                    } finally {
                        done.finish()
                    }
                }.start()
            }
            AwakeCheck.ACTION_ASK -> AwakeCheck.ask(context, id)
            AwakeCheck.ACTION_TIMEOUT -> AwakeCheck.timeout(context, id)
            AwakeCheck.ACTION_YES -> AwakeCheck.yes(context, id)
        }
    }
}

/** "Are you awake?": one big button, over the lock screen. */
class AwakeActivity : ClockBaseActivity() {
    private val handler = android.os.Handler(android.os.Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        RingScreen.showOverLock(this)
        val id = intent.getStringExtra(Alarms.EXTRA_ID) ?: return finish()
        val bar = PlentyTheme.shownBarColor(this)
        val on = PlentyTheme.onColor(bar)
        val accent = PlentyTheme.buttonColor(this)
        fun dp(v: Int) = PlentyUi.dp(this, v)
        val col = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setBackgroundColor(bar)
            setPadding(dp(28), dp(28), dp(28), dp(28))
        }
        col.addView(TextView(this).apply {
            text = getString(R.string.clk_awake_title)
            textSize = 30f
            setTextColor(on)
            gravity = Gravity.CENTER
        })
        val left = TextView(this).apply { textSize = 16f; setTextColor(on); gravity = Gravity.CENTER }
        col.addView(left, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10); bottomMargin = dp(28) })
        col.addView(TextView(this).apply {
            text = getString(R.string.clk_im_awake)
            textSize = 24f
            gravity = Gravity.CENTER
            setTypeface(typeface, android.graphics.Typeface.BOLD)
            setTextColor(PlentyTheme.onColor(accent))
            background = PlentyUi.rounded(this@AwakeActivity, accent, 36)
            minHeight = dp(96)
            isClickable = true
            setOnClickListener {
                AwakeCheck.yes(this@AwakeActivity, id)
                finish()
            }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        setContentView(col)
        val until = System.currentTimeMillis() + AwakeCheck.ANSWER_MS
        val tick = object : Runnable {
            override fun run() {
                val s = ((until - System.currentTimeMillis()) / 1000).coerceAtLeast(0)
                left.text = getString(R.string.clk_awake_left, s)
                if (s > 0) handler.postDelayed(this, 1000) else finish()
            }
        }
        tick.run()
    }

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }
}
