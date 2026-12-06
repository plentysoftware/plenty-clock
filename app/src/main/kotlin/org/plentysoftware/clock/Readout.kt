package org.plentysoftware.clock

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.IBinder
import android.provider.CalendarContract
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.speech.tts.Voice
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.TextStyle
import java.util.Locale

/**
 * The morning read-out: after a wake-up alarm is stopped (if it's turned on), a friendly "good morning" read aloud:
 * the day and date, the weather, today's calendar events and to-dos, your next alarm, and a thought for the day if
 * you like. Each part can be turned off in Settings.
 *
 * Where it comes from, all on the phone where it can be:
 * - Weather: Plenty Weather on this phone, if it shares today's forecast; otherwise Open-Meteo (free, no account)
 *   for a place you choose by name. Fetched a little before the alarm, so it's ready.
 * - Calendar: the phone's calendars (Plenty Calendar's included), with calendar access.
 * - To-dos: Plenty To Do on this phone, if it shares what's due today.
 * Read with the phone's own text-to-speech, in the most natural voice it has (a voice can be chosen in Settings).
 */
object Readout {
    const val CHANNEL = "readout"
    const val NOTE = 7400
    const val ACTION_STOP = "org.plentysoftware.clock.READOUT_STOP"

    /**
     * Plenty Weather's and Plenty To Do's "today": read-only providers guarded by the signature permission
     * org.plentysoftware.permission.SHARE_TODAY (only Plenty apps, signed with the same key, may read them). A test
     * build of Clock reads the test builds' first (".debug"), then the released apps'.
     */
    const val WEATHER_TODAY = "org.plentysoftware.weather.today"
    const val TODO_TODAY = "org.plentysoftware.todo.today"
    val WEATHER_URI: Uri get() = Uri.parse("content://$WEATHER_TODAY/today")
    val TODO_URI: Uri get() = Uri.parse("content://$TODO_TODAY/due")

    /** The providers to try, in order: the debug ones first in a debug build. */
    fun todayUris(authority: String, path: String): List<Uri> {
        val app = authority.removeSuffix(".today")
        val names = if (BuildConfig.DEBUG) listOf("$app.debug.today", authority) else listOf(authority)
        return names.map { Uri.parse("content://$it/$path") }
    }

    /** The first of [uris] that answers (an app that isn't installed, or doesn't share yet, is skipped). */
    private fun <T> firstAnswer(c: Context, uris: List<Uri>, read: (android.database.Cursor) -> T?): T? {
        for (uri in uris) {
            try {
                c.contentResolver.query(uri, null, null, null, null)?.use { cur -> return read(cur) }
            } catch (_: Exception) {
            }
        }
        return null
    }

    fun wanted(c: Context, a: ClockStore.Alarm) = when (a.readout) {
        "on" -> true
        "off" -> false
        else -> a.type == ClockStore.WAKE && ClockPrefs(c).readout
    }

    fun start(c: Context, id: String?) {
        try {
            ContextCompat.startForegroundService(c, Intent(c, ReadoutService::class.java).putExtra(Alarms.EXTRA_ID, id))
        } catch (_: Exception) {
        }
    }

    // ---------------------------------------------------------------- what's read

    /** The whole read-out, as sentences. Reads the calendar and the network: not on the screen's thread. */
    fun words(c: Context, now: Long = System.currentTimeMillis()): List<String> {
        val p = ClockPrefs(c)
        val out = ArrayList<String>()
        val zone = ZoneId.systemDefault()
        val t = Instant.ofEpochMilli(now).atZone(zone)
        val name = p.readoutName.ifBlank { org.plentysoftware.connect.Connect.client(c).personName?.substringBefore(' ').orEmpty() }
        val hello = when (t.hour) {
            in 4..11 -> R.string.clk_ro_morning
            in 12..16 -> R.string.clk_ro_afternoon
            else -> R.string.clk_ro_evening
        }
        out.add(if (name.isBlank()) c.getString(hello) + "." else c.getString(hello) + ", " + name + ".")
        if (p.readoutDate) {
            val day = t.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.getDefault())
            val month = t.month.getDisplayName(TextStyle.FULL, Locale.getDefault())
            out.add(c.getString(R.string.clk_ro_date, spokenTime(c, t.hour, t.minute), day, ordinal(t.dayOfMonth), month))
        }
        if (p.readoutWeather) weather(c)?.let { out.add(it) }
        if (p.readoutEvents) events(c, now)?.let { out.add(it) }
        if (p.readoutTodos) todos(c)?.let { out.add(it) }
        if (p.readoutAlarms) Alarms.next(c, now + 60_000)?.let { (a, at) ->
            val day = Instant.ofEpochMilli(at).atZone(zone)
            val whenText = when (day.toLocalDate()) {
                t.toLocalDate() -> c.getString(R.string.clk_today).lowercase()
                t.toLocalDate().plusDays(1) -> c.getString(R.string.clk_tomorrow).lowercase()
                else -> day.dayOfWeek.getDisplayName(TextStyle.FULL, Locale.getDefault())
            }
            out.add(c.getString(R.string.clk_ro_next_alarm, whenText, spokenTime(c, day.hour, day.minute)) + if (a.label.isNotBlank()) ", ${a.label}." else ".")
        }
        if (p.readoutQuote) out.add(c.getString(R.string.clk_ro_quote, Quotes.today(t.toLocalDate())))
        out.add(c.getString(R.string.clk_ro_bye))
        return out
    }

    /** "6:30", "6 o'clock", in the phone's 12- or 24-hour style. */
    fun spokenTime(c: Context, hour: Int, minute: Int): String {
        if (ClockFormat.is24(c)) return "%d:%02d".format(hour, minute)
        val h = if (hour % 12 == 0) 12 else hour % 12
        val ap = if (hour < 12) "a.m." else "p.m."
        return if (minute == 0) "$h $ap" else "%d:%02d %s".format(h, minute, ap)
    }

    fun ordinal(n: Int): String {
        val suffix = if (n % 100 in 11..13) "th" else when (n % 10) {
            1 -> "st"
            2 -> "nd"
            3 -> "rd"
            else -> "th"
        }
        return "$n$suffix"
    }

    // ---------------------------------------------------------------- weather

    private fun weatherCache(c: Context) = c.getSharedPreferences("plenty_clock_weather", Context.MODE_PRIVATE)

    /** Fetched ahead of the alarm (see Reminders): kept for two hours. */
    fun fetchWeather(c: Context) {
        val w = try { fromPlentyWeather(c) ?: fromOpenMeteo(c) } catch (_: Exception) { null } ?: return
        weatherCache(c).edit().putString("text", w).putLong("at", System.currentTimeMillis()).apply()
    }

    private fun weather(c: Context): String? {
        val cache = weatherCache(c)
        if (System.currentTimeMillis() - cache.getLong("at", 0) < 2 * 3600_000L) cache.getString("text", null)?.let { return it }
        return try { fromPlentyWeather(c) ?: fromOpenMeteo(c) } catch (_: Exception) { null }
    }

    /**
     * Plenty Weather's today, if it's on this phone and shares it: one row for its first place, from the forecast it
     * last fetched (columns place, temp, high, low, rain, summary, unit "C"/"F", updated (ms), and maybe warning). A
     * forecast older than a day is left for Open-Meteo instead. Its temperatures are already in your units.
     */
    private fun fromPlentyWeather(c: Context): String? = firstAnswer(c, todayUris(WEATHER_TODAY, "today")) { cur ->
        if (!cur.moveToFirst()) return@firstAnswer null
        fun s(col: String) = cur.getColumnIndex(col).takeIf { it >= 0 }?.let { try { cur.getString(it) } catch (_: Exception) { null } }
        fun n(col: String) = s(col)?.toDoubleOrNull()?.takeIf { !it.isNaN() }?.let { Math.round(it).toInt() }
        val updated = s("updated")?.toLongOrNull() ?: 0L
        if (updated > 0 && System.currentTimeMillis() - updated > 24 * 3600_000L) return@firstAnswer null
        val sentence = weatherSentence(c, s("place").orEmpty().take(80), n("temp"), n("high"), n("low"), n("rain")?.coerceIn(0, 100), s("summary").orEmpty().take(80))
        val warning = s("warning")?.trim()?.take(200)?.takeIf { it.isNotEmpty() }
        when {
            sentence == null -> null
            warning != null -> c.getString(R.string.clk_ro_warning, warning) + " " + sentence
            else -> sentence
        }
    }

    private fun fromOpenMeteo(c: Context): String? {
        val p = ClockPrefs(c)
        val lat = p.weatherLat.toDoubleOrNull() ?: return null
        val lon = p.weatherLon.toDoubleOrNull() ?: return null
        // in your units (Settings › Format), like Plenty Weather's
        val unit = if (fahrenheit(c)) "&temperature_unit=fahrenheit" else ""
        val url = "https://api.open-meteo.com/v1/forecast?latitude=$lat&longitude=$lon&current=temperature_2m,weather_code" +
            "&daily=temperature_2m_max,temperature_2m_min,precipitation_probability_max&timezone=auto&forecast_days=1$unit"
        val o = JSONObject(get(url))
        val cur = o.optJSONObject("current")
        val d = o.optJSONObject("daily")
        fun first(k: String) = d?.optJSONArray(k)?.optDouble(0)?.takeIf { !it.isNaN() }?.let { Math.round(it).toInt() }
        return weatherSentence(
            c, p.weatherPlace.substringBefore(','), cur?.optDouble("temperature_2m")?.takeIf { !it.isNaN() }?.let { Math.round(it).toInt() },
            first("temperature_2m_max"), first("temperature_2m_min"), first("precipitation_probability_max"),
            cur?.optInt("weather_code", -1)?.let { code(c, it) }.orEmpty(),
        )
    }

    private fun fahrenheit(c: Context) = try {
        Locked.unlocked(c) && org.plentysoftware.theme.PlentyRegion.fahrenheit(c)
    } catch (_: Exception) {
        false
    }

    private fun weatherSentence(c: Context, place: String, temp: Int?, high: Int?, low: Int?, rain: Int?, summary: String): String? {
        if (temp == null && high == null) return null
        val parts = ArrayList<String>()
        if (temp != null) parts.add(
            if (place.isNotBlank()) c.getString(R.string.clk_ro_weather_now_in, place, temp, summary.lowercase()).trim().removeSuffix(" and").trim()
            else c.getString(R.string.clk_ro_weather_now, temp, summary.lowercase()).trim()
        )
        if (high != null) parts.add(c.getString(R.string.clk_ro_weather_day, high, low ?: high))
        if (rain != null) parts.add(if (rain >= 10) c.getString(R.string.clk_ro_rain, rain) else c.getString(R.string.clk_ro_no_rain))
        return parts.joinToString(" ")
    }

    /** WMO weather codes in words. */
    private fun code(c: Context, w: Int): String = c.getString(
        when (w) {
            0 -> R.string.clk_wx_clear
            1, 2 -> R.string.clk_wx_partly
            3 -> R.string.clk_wx_cloudy
            45, 48 -> R.string.clk_wx_fog
            in 51..57 -> R.string.clk_wx_drizzle
            in 61..67, in 80..82 -> R.string.clk_wx_rain
            in 71..77, 85, 86 -> R.string.clk_wx_snow
            in 95..99 -> R.string.clk_wx_storm
            else -> R.string.clk_wx_mixed
        }
    )

    /** Places by name, for choosing the weather's place (Open-Meteo's geocoding): name, latitude, longitude. */
    fun findPlaces(name: String): List<Triple<String, String, String>> {
        val url = "https://geocoding-api.open-meteo.com/v1/search?count=8&language=en&format=json&name=" + URLEncoder.encode(name.trim(), "UTF-8")
        val arr = JSONObject(get(url)).optJSONArray("results") ?: return emptyList()
        return (0 until arr.length()).mapNotNull { i ->
            val o = arr.optJSONObject(i) ?: return@mapNotNull null
            val label = listOf(o.optString("name"), o.optString("admin1"), o.optString("country")).filter { it.isNotBlank() }.distinct().joinToString(", ")
            Triple(label, o.optDouble("latitude").toString(), o.optDouble("longitude").toString())
        }
    }

    private fun get(url: String): String {
        val conn = URL(url).openConnection() as HttpURLConnection
        conn.connectTimeout = 8000
        conn.readTimeout = 8000
        try {
            if (conn.responseCode !in 200..299) throw java.io.IOException("HTTP ${conn.responseCode}")
            return conn.inputStream.use { it.readBytes().toString(Charsets.UTF_8).take(512 * 1024) }
        } finally {
            conn.disconnect()
        }
    }

    // ---------------------------------------------------------------- calendar and to-dos

    private fun events(c: Context, now: Long): String? {
        if (c.checkSelfPermission(Manifest.permission.READ_CALENDAR) != PackageManager.PERMISSION_GRANTED) return null
        val zone = ZoneId.systemDefault()
        val today = Instant.ofEpochMilli(now).atZone(zone).toLocalDate()
        val start = today.atStartOfDay(zone).toInstant().toEpochMilli()
        val end = today.plusDays(1).atStartOfDay(zone).toInstant().toEpochMilli()
        val uri = CalendarContract.Instances.CONTENT_URI.buildUpon().also {
            ContentUris.appendId(it, start - 24 * 3600_000L)
            ContentUris.appendId(it, end + 24 * 3600_000L)
        }.build()
        val found = ArrayList<Triple<String, Long, Boolean>>()
        try {
            c.contentResolver.query(
                uri, arrayOf(CalendarContract.Instances.TITLE, CalendarContract.Instances.BEGIN, CalendarContract.Instances.ALL_DAY),
                "${CalendarContract.Instances.VISIBLE} = 1 AND ${CalendarContract.Instances.SELF_ATTENDEE_STATUS} != ${CalendarContract.Attendees.ATTENDEE_STATUS_DECLINED}",
                null, "${CalendarContract.Instances.BEGIN} ASC",
            )?.use { cur ->
                while (cur.moveToNext() && found.size < 50) {
                    val allDay = cur.getInt(2) == 1
                    val begin = cur.getLong(1)
                    val day = if (allDay) Instant.ofEpochMilli(begin).atZone(ZoneOffset.UTC).toLocalDate() else Instant.ofEpochMilli(begin).atZone(zone).toLocalDate()
                    if (day != today) continue
                    found.add(Triple(cur.getString(0).orEmpty().trim().ifBlank { c.getString(R.string.clk_no_title) }, begin, allDay))
                }
            }
        } catch (_: Exception) {
            return null
        }
        if (found.isEmpty()) return c.getString(R.string.clk_ro_no_events)
        val list = found.take(6).map { (title, begin, allDay) ->
            if (allDay) c.getString(R.string.clk_ro_all_day, title)
            else Instant.ofEpochMilli(begin).atZone(zone).let { c.getString(R.string.clk_ro_at, spokenTime(c, it.hour, it.minute), title) }
        }
        val head = c.resources.getQuantityString(R.plurals.clk_ro_events, found.size, found.size)
        return "$head " + join(c, list) + "."
    }

    /**
     * Plenty To Do's to-dos that are due today or overdue and not done, soonest first (columns title, list, due (ms),
     * has_time 1 or 0). One with a time today says it: "at 9 a.m., call the bank".
     */
    private fun todos(c: Context): String? = firstAnswer(c, todayUris(TODO_TODAY, "due")) { cur ->
        val col = cur.getColumnIndex("title").takeIf { it >= 0 } ?: return@firstAnswer null
        val dueCol = cur.getColumnIndex("due")
        val timeCol = cur.getColumnIndex("has_time")
        val zone = ZoneId.systemDefault()
        val today = java.time.LocalDate.now(zone)
        val titles = ArrayList<String>()
        while (cur.moveToNext() && titles.size < 50) {
            val title = (try { cur.getString(col) } catch (_: Exception) { null })?.trim()?.takeIf { it.isNotEmpty() }?.take(100) ?: continue
            val due = if (dueCol >= 0) try { cur.getLong(dueCol) } catch (_: Exception) { 0L } else 0L
            val timed = timeCol >= 0 && (try { cur.getInt(timeCol) } catch (_: Exception) { 0 }) == 1
            val at = Instant.ofEpochMilli(due).atZone(zone)
            titles.add(if (timed && due > 0 && at.toLocalDate() == today) c.getString(R.string.clk_ro_at, spokenTime(c, at.hour, at.minute), title) else title)
        }
        if (titles.isEmpty()) c.getString(R.string.clk_ro_no_todos)
        else c.resources.getQuantityString(R.plurals.clk_ro_todos, titles.size, titles.size) + " " + join(c, titles.take(5)) + "."
    }

    private fun join(c: Context, list: List<String>) = when (list.size) {
        0 -> ""
        1 -> list[0]
        else -> list.dropLast(1).joinToString("; ") + "; " + c.getString(R.string.clk_ro_and) + " " + list.last()
    }

    // ---------------------------------------------------------------- the voice

    /**
     * The voice to read with: the one chosen in Settings, else the best on the phone for its language: the most
     * natural ("very high" quality) one that works without the internet, then any that works offline.
     */
    fun bestVoice(tts: TextToSpeech, wanted: String): Voice? {
        val voices = try { tts.voices?.toList().orEmpty() } catch (_: Exception) { emptyList() }
        voices.firstOrNull { it.name == wanted }?.let { return it }
        val lang = Locale.getDefault()
        val fit = voices.filter { it.locale.language == lang.language && !it.features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) }
        return fit.sortedWith(compareBy<Voice>({ if (it.isNetworkConnectionRequired) 1 else 0 }, { if (it.locale.country == lang.country) 0 else 1 }, { -it.quality }, { it.latency }))
            .firstOrNull()
    }
}

/** Reads the morning read-out aloud, in the foreground, with a "Stop reading" button. */
class ReadoutService : Service() {
    private var tts: TextToSpeech? = null
    @Volatile private var stopped = false

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == Readout.ACTION_STOP) {
            stopped = true
            finish()
            return START_NOT_STICKY
        }
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(Readout.CHANNEL, getString(R.string.clk_channel_readout), NotificationManager.IMPORTANCE_LOW))
        val stop = PendingIntent.getService(this, 31, Intent(this, ReadoutService::class.java).setAction(Readout.ACTION_STOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val n = NotificationCompat.Builder(this, Readout.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(getString(R.string.clk_readout))
            .setContentText(getString(R.string.clk_readout_reading))
            .addAction(0, getString(R.string.clk_readout_stop), stop)
            .setOngoing(true)
            .setSilent(true)
            .build()
        try {
            ServiceCompat.startForeground(this, Readout.NOTE, n, if (Build.VERSION.SDK_INT >= 29) ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK else 0)
        } catch (_: Exception) {
            stopSelf()
            return START_NOT_STICKY
        }
        val sample = intent?.getBooleanExtra("sample", false) == true
        Thread {
            val lines = if (sample) listOf(getString(R.string.clk_readout_sample)) else try { Readout.words(this) } catch (_: Exception) { emptyList() }
            if (stopped || lines.isEmpty()) {
                finish()
                return@Thread
            }
            speak(lines)
        }.start()
        return START_NOT_STICKY
    }

    private fun speak(lines: List<String>) {
        val prefs = ClockPrefs(this)
        tts = TextToSpeech(applicationContext) { status ->
            val t = tts ?: return@TextToSpeech
            if (status != TextToSpeech.SUCCESS || stopped) {
                finish()
                return@TextToSpeech
            }
            Readout.bestVoice(t, prefs.readoutVoice)?.let { t.setVoice(it) } ?: t.setLanguage(Locale.getDefault())
            t.setSpeechRate(prefs.readoutSpeed.coerceIn(50, 200) / 100f)
            t.setAudioAttributes(android.media.AudioAttributes.Builder().setUsage(android.media.AudioAttributes.USAGE_ASSISTANT)
                .setContentType(android.media.AudioAttributes.CONTENT_TYPE_SPEECH).build())
            t.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(id: String?) {}
                override fun onDone(id: String?) { if (id == "last") finish() }
                @Deprecated("Deprecated in Java")
                override fun onError(id: String?) { finish() }
            })
            lines.forEachIndexed { i, line ->
                t.speak(line, TextToSpeech.QUEUE_ADD, null, if (i == lines.size - 1) "last" else "l$i")
                t.playSilentUtterance(350, TextToSpeech.QUEUE_ADD, "p$i")
            }
        }
    }

    private fun finish() {
        try {
            tts?.stop()
            tts?.shutdown()
        } catch (_: Exception) {
        }
        tts = null
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onDestroy() {
        stopped = true
        try {
            tts?.shutdown()
        } catch (_: Exception) {
        }
        super.onDestroy()
    }
}
