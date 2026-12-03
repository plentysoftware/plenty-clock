package org.plentysoftware.clock

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Typeface
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import android.text.format.DateFormat
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import java.util.Date

/**
 * An alarm or timer going off: the sound (the alarm's own, the app's, or the phone's), getting louder slowly if
 * you like, vibration, and the ringing screen over the lock screen. Stops by itself after Silence after.
 */
object Ringing {
    const val ALARM = "alarm"
    const val TIMER = "timer"
    const val CHANNEL = "ringing"
    const val NOTE_ID = 7002
    const val ACTION_STOP = "org.plentysoftware.clock.STOP"
    const val ACTION_SNOOZE = "org.plentysoftware.clock.SNOOZE"
    const val ACTION_MINUTE = "org.plentysoftware.clock.MINUTE"
    const val ACTION_MUSIC_OK = "org.plentysoftware.clock.MUSIC_OK"
    const val ACTION_MUSIC_FAILED = "org.plentysoftware.clock.MUSIC_FAILED"

    /** The alarm whose music the ringing screen has already asked Plenty Music for (so it asks once). */
    @Volatile var musicAskedFor: String? = null

    /** The alarm's sound, if it's music from Plenty Music. */
    fun musicSound(context: Context, kind: String, id: String): String? =
        if (kind == ALARM) ClockStore.get(context).alarm(id)?.sound?.takeIf { WakeMusic.isMusic(it) } else null

    /** What's ringing now (kind, id), for the ringing screen. */
    @Volatile var now: Pair<String, String>? = null
    private val listeners = ArrayList<() -> Unit>()
    fun onChange(l: () -> Unit) = synchronized(listeners) { listeners.add(l) }
    fun removeListener(l: () -> Unit) = synchronized(listeners) { listeners.remove(l) }
    fun changed() = Handler(Looper.getMainLooper()).post { synchronized(listeners) { listeners.toList() }.forEach { it() } }

    fun start(context: Context, kind: String, id: String) {
        val i = Intent(context, RingService::class.java).putExtra("kind", kind).putExtra(Alarms.EXTRA_ID, id)
        ContextCompat.startForegroundService(context, i)
    }

    fun stop(context: Context) {
        val (kind, id) = now ?: return
        if (kind == TIMER) Timers.finished(context, id)
        context.stopService(Intent(context, RingService::class.java))
    }

    fun snooze(context: Context) {
        val (kind, id) = now ?: return
        if (kind == ALARM) {
            if (musicSound(context, kind, id) != null) WakeMusic.pause(context)
            val a = ClockStore.get(context).alarm(id)
            val mins = a?.snooze?.takeIf { it > 0 } ?: ClockPrefs(context).snoozeMinutes
            Snooze.snooze(context, id, mins)
        }
        context.stopService(Intent(context, RingService::class.java))
    }

    fun addMinute(context: Context) {
        val (kind, id) = now ?: return
        if (kind != TIMER) return
        Timers.finished(context, id)
        Timers.get(context, id)?.let { Timers.resume(context, it.id) }
        Timers.addMinute(context, id)
        context.stopService(Intent(context, RingService::class.java))
    }

    fun channel(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CHANNEL, c.getString(R.string.clk_channel_ringing), NotificationManager.IMPORTANCE_HIGH).apply {
            setSound(null, null)
            enableVibration(false)
            setBypassDnd(true)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        })
    }

    /** "Work" or "Alarm", "Pasta" or "Timer". */
    fun title(c: Context, kind: String, id: String): String = if (kind == ALARM) {
        ClockStore.get(c).alarm(id)?.label?.takeIf { it.isNotBlank() } ?: c.getString(R.string.clk_alarm)
    } else {
        Timers.get(c, id)?.label?.takeIf { it.isNotBlank() } ?: c.getString(R.string.clk_times_up)
    }
}

class RingService : Service() {
    private var player: MediaPlayer? = null
    private var vibrator: Vibrator? = null
    private val handler = Handler(Looper.getMainLooper())
    private val musicWait = Handler(Looper.getMainLooper())
    private var volume = 0f
    private var focus: android.media.AudioFocusRequest? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            Ringing.ACTION_STOP -> { Ringing.stop(this); return START_NOT_STICKY }
            Ringing.ACTION_SNOOZE -> { Ringing.snooze(this); return START_NOT_STICKY }
            Ringing.ACTION_MINUTE -> { Ringing.addMinute(this); return START_NOT_STICKY }
            Ringing.ACTION_MUSIC_OK -> { musicWait.removeCallbacksAndMessages(null); if (Ringing.now == null) stopSelf(); return START_NOT_STICKY }
            Ringing.ACTION_MUSIC_FAILED -> {
                musicWait.removeCallbacksAndMessages(null)
                val ringing = Ringing.now
                if (ringing == null) stopSelf() else if (player == null) ringSound(ringing.first, ringing.second, ignoreMusic = true)
                return START_NOT_STICKY
            }
        }
        val kind = intent?.getStringExtra("kind") ?: Ringing.ALARM
        val id = intent?.getStringExtra(Alarms.EXTRA_ID) ?: run { stopSelf(); return START_NOT_STICKY }
        val store = ClockStore.get(this)
        if (kind == Ringing.ALARM && store.alarm(id) == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        // a second one while one rings: the new one takes over
        stopSound()
        if (Ringing.now != kind to id) Ringing.musicAskedFor = null
        Ringing.now = kind to id
        Ringing.channel(this)
        val note = notification(kind, id)
        ServiceCompat.startForeground(this, Ringing.NOTE_ID, note, if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SYSTEM_EXEMPTED else 0)
        if (kind == Ringing.ALARM) Alarms.rang(this, id)
        // a timer that rang is stopped at 0 straight away (Add a minute or Start again from there)
        else Timers.finished(this, id)
        play(kind, id)
        Ringing.changed()
        val prefs = ClockPrefs(this)
        handler.removeCallbacksAndMessages(null)
        if (prefs.silenceAfter > 0) handler.postDelayed({
            // nobody answered: an alarm snoozes once more if it can, a timer stops
            if (kind == Ringing.ALARM) Ringing.snooze(this) else Ringing.stop(this)
        }, prefs.silenceAfter * 60_000L)
        return START_NOT_STICKY
    }

    private fun notification(kind: String, id: String): Notification {
        val ring = Intent(this, RingActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_NO_USER_ACTION)
        val full = PendingIntent.getActivity(this, 2, ring, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        fun action(a: String, req: Int) = PendingIntent.getService(this, req, Intent(this, RingService::class.java).setAction(a), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val b = NotificationCompat.Builder(this, Ringing.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(Ringing.title(this, kind, id))
            .setContentText(if (kind == Ringing.ALARM) DateFormat.getTimeFormat(this).format(Date()) else getString(R.string.clk_timer_done))
            .setCategory(if (kind == Ringing.ALARM) NotificationCompat.CATEGORY_ALARM else NotificationCompat.CATEGORY_ALARM)
            .setPriority(NotificationCompat.PRIORITY_MAX)
            .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
            .setFullScreenIntent(full, true)
            .setContentIntent(full)
            .setOngoing(true)
        if (kind == Ringing.ALARM) b.addAction(0, getString(R.string.clk_snooze), action(Ringing.ACTION_SNOOZE, 11))
        else b.addAction(0, getString(R.string.clk_add_minute), action(Ringing.ACTION_MINUTE, 12))
        b.addAction(0, getString(R.string.clk_stop), action(Ringing.ACTION_STOP, 10))
        return b.build()
    }

    private fun play(kind: String, id: String) {
        val alarm = if (kind == Ringing.ALARM) ClockStore.get(this).alarm(id) else null
        if (Ringing.musicSound(this, kind, id) != null) {
            // the ringing screen asks Plenty Music to play; if no music has started in a while, the usual sound rings
            if (alarm?.vibrate != false) vibrate()
            musicWait.removeCallbacksAndMessages(null)
            musicWait.postDelayed({ if (player == null && Ringing.now == kind to id) ringSound(kind, id, ignoreMusic = true) }, WakeMusic.WAIT_MS)
            return
        }
        ringSound(kind, id, ignoreMusic = false)
        if (alarm?.vibrate != false) vibrate()
    }

    private fun ringSound(kind: String, id: String, ignoreMusic: Boolean) {
        val prefs = ClockPrefs(this)
        val alarm = if (kind == Ringing.ALARM) ClockStore.get(this).alarm(id) else null
        val chosen = when (kind) {
            Ringing.ALARM -> alarm?.sound?.takeUnless { it.isEmpty() || (ignoreMusic && WakeMusic.isMusic(it)) }
                ?: prefs.alarmSound.takeUnless { it.isEmpty() || WakeMusic.isMusic(it) }
            else -> prefs.timerSound.ifEmpty { null }
        }
        val uri = chosen?.let { Uri.parse(it) } ?: RingtoneManager.getActualDefaultRingtoneUri(this, RingtoneManager.TYPE_ALARM)
            ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM) ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
        val attrs = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build()
        val am = getSystemService(AudioManager::class.java)
        focus = android.media.AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT).setAudioAttributes(attrs).build().also { am.requestAudioFocus(it) }
        val slow = prefs.louderSlowly && kind == Ringing.ALARM
        volume = if (slow) 0.05f else 1f
        player = try {
            MediaPlayer().apply {
                setAudioAttributes(attrs)
                setDataSource(this@RingService, uri)
                isLooping = true
                setVolume(volume, volume)
                prepare()
                start()
            }
        } catch (_: Exception) {
            // the chosen sound is gone: the phone's alarm sound
            try {
                MediaPlayer().apply {
                    setAudioAttributes(attrs)
                    setDataSource(this@RingService, RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM))
                    isLooping = true
                    prepare()
                    start()
                }
            } catch (_: Exception) {
                null
            }
        }
        if (slow) rise()
    }

    /** From quiet to full over about a minute. */
    private fun rise() {
        handler.postDelayed(object : Runnable {
            override fun run() {
                val p = player ?: return
                volume = (volume + 0.05f).coerceAtMost(1f)
                try {
                    p.setVolume(volume, volume)
                } catch (_: Exception) {
                    return
                }
                if (volume < 1f) handler.postDelayed(this, 3000)
            }
        }, 3000)
    }

    private fun vibrate() {
        val v = if (Build.VERSION.SDK_INT >= 31) getSystemService(VibratorManager::class.java).defaultVibrator else @Suppress("DEPRECATION") getSystemService(Vibrator::class.java)
        vibrator = v
        val attrs = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()
        @Suppress("DEPRECATION")
        v.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 600, 400, 600, 1200), 0), attrs)
    }

    private fun stopSound() {
        handler.removeCallbacksAndMessages(null)
        musicWait.removeCallbacksAndMessages(null)
        try { player?.stop() } catch (_: Exception) {}
        player?.release()
        player = null
        vibrator?.cancel()
        vibrator = null
        focus?.let { getSystemService(AudioManager::class.java).abandonAudioFocusRequest(it) }
        focus = null
    }

    override fun onDestroy() {
        stopSound()
        Ringing.now = null
        Ringing.changed()
        super.onDestroy()
    }
}

/** The ringing screen: over the lock screen, the time, the label, and big Snooze and Stop buttons. */
class RingActivity : ClockBaseActivity() {
    private val update = { runOnUiThread { if (Ringing.now == null) finish() else draw() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true)
            setTurnScreenOn(true)
            getSystemService(KeyguardManager::class.java)?.requestDismissKeyguard(this, null)
        } else {
            @Suppress("DEPRECATION")
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED or WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON)
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        Ringing.onChange(update)
        if (Ringing.now == null) {
            finish()
            return
        }
        draw()
        askForMusic()
    }

    /** Wake-up music: ask Plenty Music to play (once for each ring). */
    private fun askForMusic() {
        val (kind, id) = Ringing.now ?: return
        val sound = Ringing.musicSound(this, kind, id) ?: return
        if (Ringing.musicAskedFor == id) return
        Ringing.musicAskedFor = id
        val fade = if (ClockPrefs(this).louderSlowly) 60 else 5
        if (!WakeMusic.play(this, sound, fade)) tellService(Ringing.ACTION_MUSIC_FAILED)
    }

    private fun tellService(action: String) {
        try { startService(Intent(this, RingService::class.java).setAction(action)) } catch (_: Exception) {}
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == WakeMusic.REQUEST) tellService(if (resultCode == RESULT_OK) Ringing.ACTION_MUSIC_OK else Ringing.ACTION_MUSIC_FAILED)
    }

    override fun onDestroy() {
        Ringing.removeListener(update)
        super.onDestroy()
    }

    private fun draw() {
        val (kind, id) = Ringing.now ?: return
        val bar = PlentyTheme.shownBarColor(this)
        val on = PlentyTheme.onColor(bar)
        val accent = PlentyTheme.buttonColor(this)
        val dm = resources.displayMetrics
        // sideways (or a short screen): the time on the left, the buttons on the right, so Stop is never off the screen
        val wide = dm.widthPixels > dm.heightPixels
        val p = PlentyUi.dp(this, if (wide) 24 else 28)
        val words = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }
        words.addView(TextView(this).apply {
            text = getString(if (kind == Ringing.ALARM) R.string.clk_alarm else R.string.clk_timer)
            setTextColor(PlentyTheme.readableAccent(accent, bar, true))
            textSize = 16f
            gravity = Gravity.CENTER
            setTypeface(typeface, Typeface.BOLD)
        })
        words.addView(TextView(this).apply {
            text = DateFormat.getTimeFormat(this@RingActivity).format(Date())
            setTextColor(on)
            typeface = Typeface.create("sans-serif-light", Typeface.NORMAL)
            gravity = Gravity.CENTER
            fit(this, 76f)
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(76f)))
        words.addView(TextView(this).apply {
            text = Ringing.title(this@RingActivity, kind, id)
            setTextColor(on)
            textSize = 24f
            gravity = Gravity.CENTER
            maxLines = 3
            ellipsize = android.text.TextUtils.TruncateAt.END
        })
        fun big(label: String, filled: Boolean, onClick: () -> Unit) = TextView(this).apply {
            text = label
            gravity = Gravity.CENTER
            textSize = 20f
            maxLines = 2
            setTypeface(typeface, Typeface.BOLD)
            val bg = if (filled) accent else PlentyTheme.mix(bar, on, 0.16f)
            setTextColor(PlentyTheme.onColor(bg))
            background = PlentyUi.rounded(this@RingActivity, bg, 36)
            minHeight = PlentyUi.dp(this@RingActivity, 72)
            setPadding(PlentyUi.dp(this@RingActivity, 16), PlentyUi.dp(this@RingActivity, 8), PlentyUi.dp(this@RingActivity, 16), PlentyUi.dp(this@RingActivity, 8))
            isClickable = true
            setOnClickListener { onClick(); finish() }
        }
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER }
        val first = if (kind == Ringing.ALARM) {
            big(getString(R.string.clk_snooze_for, ClockStore.get(this).alarm(id)?.snooze?.takeIf { it > 0 } ?: ClockPrefs(this).snoozeMinutes), false) { Ringing.snooze(this) }
        } else {
            big(getString(R.string.clk_add_minute), false) { Ringing.addMinute(this) }
        }
        buttons.addView(first, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        buttons.addView(big(getString(R.string.clk_stop), true) { Ringing.stop(this) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = PlentyUi.dp(this@RingActivity, 14) })

        val root = LinearLayout(this).apply {
            setBackgroundColor(bar)
            setPadding(p, p, p, p)
        }
        if (wide) {
            root.orientation = LinearLayout.HORIZONTAL
            root.gravity = Gravity.CENTER_VERTICAL
            root.addView(android.widget.ScrollView(this).apply { isFillViewport = true; addView(words.apply { gravity = Gravity.CENTER }) },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f))
            root.addView(buttons, LinearLayout.LayoutParams(minOf(PlentyUi.dp(this, 320), dm.widthPixels / 2), ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = p })
        } else {
            root.orientation = LinearLayout.VERTICAL
            root.gravity = Gravity.CENTER_HORIZONTAL
            // the words in the top part of the screen (scrolling if text is very large), the buttons always at the bottom
            root.addView(android.widget.ScrollView(this).apply {
                isFillViewport = true
                addView(LinearLayout(this@RingActivity).apply {
                    orientation = LinearLayout.VERTICAL
                    gravity = Gravity.CENTER_HORIZONTAL
                    setPadding(0, minOf(PlentyUi.dp(this@RingActivity, 72), dm.heightPixels / 12), 0, 0)
                    addView(words, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                })
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            root.addView(buttons, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = p })
        }
        // clear of the status bar, the gesture bar and a camera cut-out, whichever way round the phone is
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val i = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout())
            v.setPadding(p + i.left, p + i.top, p + i.right, p + i.bottom)
            insets
        }
        setContentView(root)
        androidx.core.view.ViewCompat.requestApplyInsets(root)
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        if (keyCode == KeyEvent.KEYCODE_VOLUME_UP || keyCode == KeyEvent.KEYCODE_VOLUME_DOWN) {
            when (ClockPrefs(this).volumeButtons) {
                "snooze" -> { Ringing.snooze(this); finish(); return true }
                "stop" -> { Ringing.stop(this); finish(); return true }
            }
        }
        return super.onKeyDown(keyCode, event)
    }

    /** Back does nothing while it rings: Snooze or Stop. */
    override fun onBackPressedCompat(): Boolean = true
}
