package org.plentysoftware.clock

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioManager
import android.media.ToneGenerator
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

/**
 * The interval timer (for workouts): rounds of work and rest, with a beep at each change (one for go, two for rest,
 * three at the end), and the countdown in a notification. It keeps going with the screen off.
 */
object Intervals {
    const val CHANNEL = "intervals"
    const val NOTE = 7500
    const val ACTION_STOP = "org.plentysoftware.clock.INTERVALS_STOP"

    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_intervals")

    /** Where it's up to: [round] (from 1), working or resting, ms left in this part, and whether it's all done. */
    data class Phase(val round: Int, val work: Boolean, val leftMs: Long, val done: Boolean)

    fun running(c: Context) = prefs(c).getLong("started", 0) != 0L

    /** Works out the part it's in, [elapsed] ms after the start. */
    fun phase(work: Int, rest: Int, rounds: Int, elapsed: Long): Phase {
        val w = work * 1000L
        val r = rest * 1000L
        val cycle = w + r
        val total = rounds * w + (rounds - 1).coerceAtLeast(0) * r
        if (elapsed >= total) return Phase(rounds, false, 0, true)
        val round = (elapsed / cycle).toInt()
        val inCycle = elapsed % cycle
        return if (inCycle < w) Phase(round + 1, true, w - inCycle, false) else Phase(round + 1, false, cycle - inCycle, false)
    }

    fun now(c: Context): Phase? {
        val p = prefs(c)
        val started = p.getLong("started", 0)
        if (started == 0L) return null
        return phase(p.getInt("work", 40), p.getInt("rest", 20), p.getInt("rounds", 8), SystemClock.elapsedRealtime() - started)
    }

    fun rounds(c: Context) = prefs(c).getInt("rounds", 8)

    fun start(c: Context) {
        val s = ClockPrefs(c)
        prefs(c).edit().putLong("started", SystemClock.elapsedRealtime()).putInt("work", s.intervalWork.coerceIn(5, 3600))
            .putInt("rest", s.intervalRest.coerceIn(0, 3600)).putInt("rounds", s.intervalRounds.coerceIn(1, 99)).apply()
        ContextCompat.startForegroundService(c, Intent(c, IntervalService::class.java))
    }

    fun stop(c: Context) {
        prefs(c).edit().clear().apply()
        c.stopService(Intent(c, IntervalService::class.java))
    }
}

class IntervalService : Service() {
    private val handler = Handler(Looper.getMainLooper())
    private var tones: ToneGenerator? = null
    private var last: Intervals.Phase? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == Intervals.ACTION_STOP || !Intervals.running(this)) {
            Intervals.stop(this)
            stopSelf()
            return START_NOT_STICKY
        }
        getSystemService(NotificationManager::class.java).createNotificationChannel(
            NotificationChannel(Intervals.CHANNEL, getString(R.string.clk_channel_intervals), NotificationManager.IMPORTANCE_LOW)
        )
        try {
            ServiceCompat.startForeground(this, Intervals.NOTE, note(Intervals.now(this)), if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED else 0)
        } catch (_: Exception) {
            stopSelf()
            return START_NOT_STICKY
        }
        tones = try { ToneGenerator(AudioManager.STREAM_ALARM, 90) } catch (_: Exception) { null }
        beep(1)
        handler.removeCallbacksAndMessages(null)
        tick()
        return START_NOT_STICKY
    }

    private fun tick() {
        val p = Intervals.now(this)
        if (p == null) {
            stopSelf()
            return
        }
        val was = last
        if (was != null && (was.work != p.work || was.round != p.round || p.done)) {
            beep(if (p.done) 3 else if (p.work) 1 else 2)
            getSystemService(NotificationManager::class.java).notify(Intervals.NOTE, note(p))
        }
        last = p
        if (p.done) {
            handler.postDelayed({ Intervals.stop(this) }, 1500)
            return
        }
        handler.postDelayed({ tick() }, 200)
    }

    private fun beep(n: Int) {
        val t = tones ?: return
        repeat(n) { i -> handler.postDelayed({ try { t.startTone(ToneGenerator.TONE_PROP_BEEP, 220) } catch (_: Exception) {} }, i * 330L) }
    }

    private fun note(p: Intervals.Phase?) = NotificationCompat.Builder(this, Intervals.CHANNEL)
        .setSmallIcon(R.drawable.ic_notification)
        .setContentTitle(getString(R.string.clk_intervals))
        .setContentText(p?.let { getString(if (it.work) R.string.clk_interval_work_round else R.string.clk_interval_rest_round, it.round, Intervals.rounds(this)) } ?: "")
        .setUsesChronometer(p != null && !p.done)
        .setChronometerCountDown(true)
        .setWhen(System.currentTimeMillis() + (p?.leftMs ?: 0))
        .setShowWhen(true)
        .setOngoing(true)
        .setSilent(true)
        .setContentIntent(PendingIntent.getActivity(this, 51, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.TIMER), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
        .addAction(0, getString(R.string.clk_stop), PendingIntent.getService(this, 52, Intent(this, IntervalService::class.java).setAction(Intervals.ACTION_STOP), PendingIntent.FLAG_IMMUTABLE))
        .build()

    override fun onDestroy() {
        handler.removeCallbacksAndMessages(null)
        tones?.release()
        tones = null
        super.onDestroy()
    }
}
