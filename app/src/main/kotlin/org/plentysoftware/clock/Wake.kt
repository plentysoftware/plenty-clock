package org.plentysoftware.clock

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.VibrationEffect
import android.provider.CalendarContract
import java.time.Instant
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneOffset

/** Vibration patterns for alarms. */
object Vibes {
    const val PULSE = "pulse"
    const val HEARTBEAT = "heartbeat"
    const val LONG = "long"
    const val RAPID = "rapid"
    const val RISING = "rising"
    val ALL = listOf(PULSE, HEARTBEAT, LONG, RAPID, RISING)

    fun name(c: Context, p: String) = c.getString(
        when (p) {
            HEARTBEAT -> R.string.clk_vibe_heartbeat
            LONG -> R.string.clk_vibe_long
            RAPID -> R.string.clk_vibe_rapid
            RISING -> R.string.clk_vibe_rising
            else -> R.string.clk_vibe_pulse
        }
    )

    /** The pattern, repeating from the start. */
    fun effect(p: String, amplitude: Boolean): VibrationEffect = when (p) {
        HEARTBEAT -> VibrationEffect.createWaveform(longArrayOf(0, 110, 120, 160, 900), 0)
        LONG -> VibrationEffect.createWaveform(longArrayOf(0, 1500, 900), 0)
        RAPID -> VibrationEffect.createWaveform(longArrayOf(0, 180, 180), 0)
        RISING -> if (amplitude) VibrationEffect.createWaveform(
            longArrayOf(0, 400, 300, 400, 300, 400, 300, 700, 900),
            intArrayOf(0, 60, 0, 120, 0, 190, 0, 255, 0), 0,
        ) else VibrationEffect.createWaveform(longArrayOf(0, 300, 400, 500, 400, 800, 900), 0)
        else -> VibrationEffect.createWaveform(longArrayOf(0, 600, 400, 600, 1200), 0)
    }

    /** A short taste of the pattern, for choosing one. */
    fun sample(c: Context, p: String) {
        val v = if (Build.VERSION.SDK_INT >= 31) c.getSystemService(android.os.VibratorManager::class.java).defaultVibrator
        else @Suppress("DEPRECATION") c.getSystemService(android.os.Vibrator::class.java)
        try {
            v.vibrate(effect(p, v.hasAmplitudeControl()))
            android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ v.cancel() }, 2500)
        } catch (_: Exception) {
        }
    }
}

/**
 * Words for "Prove you're awake": plain everyday words of ten letters or fewer that anyone can spell half asleep.
 * Nothing rude, nothing sad, nothing that could upset anyone.
 */
object Words {
    val ALL = listOf(
        "apple", "ball", "bat", "dog", "cat", "sister", "brother", "girlfriend", "boyfriend", "light",
        "pencil", "banana", "orange", "garden", "window", "kitchen", "pillow", "blanket", "coffee", "butter",
        "bread", "cheese", "rocket", "planet", "ocean", "river", "mountain", "forest", "flower", "sunshine",
        "rainbow", "cloud", "summer", "winter", "autumn", "spring", "morning", "breakfast", "sandwich", "guitar",
        "piano", "drum", "bicycle", "scooter", "train", "truck", "tractor", "garage", "bucket", "ladder",
        "hammer", "basket", "jacket", "shoes", "socks", "button", "ribbon", "candle", "mirror", "carpet",
        "table", "chair", "sofa", "school", "teacher", "doctor", "nurse", "farmer", "painter", "kitten",
        "puppy", "rabbit", "turtle", "penguin", "dolphin", "koala", "kangaroo", "wombat", "parrot", "eagle",
        "beach", "island", "castle", "bridge", "market", "library", "picnic", "holiday", "birthday", "present",
        "family", "friend", "mother", "father", "grandma", "grandpa", "cousin", "neighbour", "number", "letter",
        "paper", "notebook", "ruler", "marble", "puzzle", "kite", "balloon", "cookie", "pancake", "honey",
        "lemon", "carrot", "potato", "tomato", "toast", "teapot", "garden", "sunrise", "pumpkin", "lizard",
    ).distinct()

    /** A word, different from [not] (the last one, so it isn't the same twice running). */
    fun pick(not: String? = null): String {
        var w: String
        do {
            w = ALL.random()
        } while (w == not && ALL.size > 1)
        return w
    }

    /** What was typed matches, ignoring capitals and spaces at the ends. */
    fun matches(word: String, typed: String) = typed.trim().equals(word.trim(), ignoreCase = true)
}

/** A short line to start the day with (from long ago, or proverbs), for the morning read-out if it's turned on. */
object Quotes {
    val ALL = listOf(
        "Well begun is half done. Aristotle.",
        "A journey of a thousand miles begins with a single step. Lao Tzu.",
        "Energy and persistence conquer all things. Benjamin Franklin.",
        "Little by little, one travels far. A Spanish proverb.",
        "Do what you can, with what you have, where you are. Theodore Roosevelt.",
        "Nothing will work unless you do. Maya Angelou.",
        "The best way out is always through. Robert Frost.",
        "Patience is bitter, but its fruit is sweet. Aristotle.",
        "Every day is a new beginning. A proverb.",
        "Fall seven times, stand up eight. A Japanese proverb.",
        "He who has a why to live can bear almost any how. Friedrich Nietzsche.",
        "The future depends on what you do today. Mahatma Gandhi.",
        "It does not matter how slowly you go, as long as you do not stop. Confucius.",
        "Be kind, for everyone you meet is fighting a hard battle. Ian Maclaren.",
        "Today is the first day of the rest of your life. A saying.",
        "Make each day your masterpiece. John Wooden.",
        "Happiness depends upon ourselves. Aristotle.",
        "Courage is grace under pressure. Ernest Hemingway.",
        "What we think, we become. A saying of the Buddha.",
        "Begin, and the work will be completed. Marcus Aurelius.",
        "Waste no more time arguing what a good person should be. Be one. Marcus Aurelius.",
        "Luck is what happens when preparation meets opportunity. Seneca.",
        "While we wait for life, life passes. Seneca.",
        "Great things are done by a series of small things brought together. Vincent van Gogh.",
        "Keep your face to the sunshine and you cannot see a shadow. Helen Keller.",
        "Alone we can do so little; together we can do so much. Helen Keller.",
        "Act as if what you do makes a difference. It does. William James.",
        "Write it on your heart that every day is the best day in the year. Ralph Waldo Emerson.",
        "Do not wait; the time will never be just right. Napoleon Hill.",
        "Well done is better than well said. Benjamin Franklin.",
        "Early to bed and early to rise makes a man healthy, wealthy and wise. Benjamin Franklin.",
        "The secret of getting ahead is getting started. A saying.",
        "Simplicity is the ultimate sophistication. A saying.",
        "No act of kindness, however small, is ever wasted. Aesop.",
        "Slow and steady wins the race. Aesop.",
        "Where there is a will, there is a way. A proverb.",
        "Many hands make light work. A proverb.",
        "The early bird catches the worm. A proverb.",
        "A smooth sea never made a skilled sailor. A proverb.",
        "Knowing is not enough; we must apply. Johann Wolfgang von Goethe.",
    )

    /** The same line all day, a different one each day. */
    fun today(day: LocalDate = LocalDate.now()) = ALL[Math.floorMod(day.toEpochDay(), ALL.size.toLong()).toInt()]
}

/**
 * Sleep: how long is enough. The Sleep Health Foundation (Australia) recommends 7 to 9 hours a night for adults.
 * Under 6 is red, 6 to 7 (or more than 10) yellow, 7 to 10 green.
 */
object Sleep {
    const val GREEN = 2
    const val YELLOW = 1
    const val RED = 0

    fun zone(minutes: Int) = when {
        minutes < 6 * 60 -> RED
        minutes < 7 * 60 -> YELLOW
        minutes <= 10 * 60 -> GREEN
        else -> YELLOW
    }

    fun colour(zone: Int) = when (zone) {
        GREEN -> 0xFF2E9E5B.toInt()
        YELLOW -> 0xFFE0A82E.toInt()
        else -> 0xFFD9534F.toInt()
    }

    fun words(c: Context, minutes: Int) = c.getString(
        when (zone(minutes)) {
            GREEN -> R.string.clk_sleep_green
            YELLOW -> if (minutes > 10 * 60) R.string.clk_sleep_long else R.string.clk_sleep_yellow
            else -> R.string.clk_sleep_red
        }
    )

    /** The time to go to bed to wake at [hour]:[minute] after [minutes] of sleep. */
    fun bedtime(hour: Int, minute: Int, minutes: Int): LocalTime = LocalTime.of(hour, minute).minusMinutes(minutes.toLong())

    /**
     * Bedtimes that wake you between sleep cycles (about 90 minutes each, with 15 minutes to fall asleep): six
     * cycles (9 h), five (7 h 30) and four (6 h). Each: the sleep it gives (minutes) and when to go to bed.
     */
    fun cycles(hour: Int, minute: Int): List<Pair<Int, LocalTime>> = listOf(6, 5, 4).map { n ->
        val sleep = n * 90
        sleep to LocalTime.of(hour, minute).minusMinutes((sleep + 15).toLong())
    }

    /** "8 h", "7 h 30 min". */
    fun hoursText(c: Context, minutes: Int) =
        if (minutes % 60 == 0) c.getString(R.string.clk_hours, minutes / 60) else c.getString(R.string.clk_hours_minutes, minutes / 60, minutes % 60)
}

/**
 * Public holidays, for alarms that skip them: the all-day days in the calendar chosen in Settings (Plenty Calendar's
 * holidays, or any holiday calendar on the phone). Kept in device storage, so they still count after a restart
 * before the phone is unlocked, and looked up again twice a day.
 */
object Holidays {
    private fun prefs(c: Context) = Locked.prefs(c, "plenty_clock_set")
    private const val EVERY = 12 * 3600_000L

    data class Calendar(val id: Long, val name: String, val account: String)

    fun allowed(c: Context) = c.checkSelfPermission(Manifest.permission.READ_CALENDAR) == PackageManager.PERMISSION_GRANTED

    /** The holidays, as last looked up. */
    fun days(c: Context): Set<LocalDate> = prefs(c).getString("holidays", "").orEmpty().split(',')
        .mapNotNull { try { LocalDate.parse(it) } catch (_: Exception) { null } }.toSet()

    /** Looks them up again if it's been a while (or [force]). Reads the calendar: not on the screen's thread. */
    fun refresh(c: Context, force: Boolean = false) {
        if (!Locked.unlocked(c)) return
        val prefs = ClockPrefs(c)
        val cal = prefs.holidaysCalendar
        val p = prefs(c)
        if (!force && System.currentTimeMillis() - p.getLong("holidays_at", 0) < EVERY && p.getLong("holidays_cal", -2) == cal) return
        val found = if (cal < 0 || !allowed(c)) emptySet() else read(c, cal)
        p.edit().putString("holidays", found.sorted().joinToString(",")).putLong("holidays_at", System.currentTimeMillis()).putLong("holidays_cal", cal).apply()
    }

    private fun read(c: Context, calendar: Long): Set<LocalDate> {
        val now = System.currentTimeMillis()
        val uri = CalendarContract.Instances.CONTENT_URI.buildUpon().also {
            ContentUris.appendId(it, now - 2 * 24 * 3600_000L)
            ContentUris.appendId(it, now + 400L * 24 * 3600_000L)
        }.build()
        val out = HashSet<LocalDate>()
        try {
            c.contentResolver.query(
                uri, arrayOf(CalendarContract.Instances.BEGIN, CalendarContract.Instances.END, CalendarContract.Instances.ALL_DAY),
                "${CalendarContract.Instances.CALENDAR_ID} = ?", arrayOf(calendar.toString()), null,
            )?.use { cur ->
                while (cur.moveToNext() && out.size < 2000) {
                    if (cur.getInt(2) != 1) continue
                    // all-day: midnight UTC to midnight UTC; each day in it
                    var d = Instant.ofEpochMilli(cur.getLong(0)).atZone(ZoneOffset.UTC).toLocalDate()
                    val end = Instant.ofEpochMilli(cur.getLong(1)).atZone(ZoneOffset.UTC).toLocalDate()
                    do {
                        out.add(d)
                        d = d.plusDays(1)
                    } while (d.isBefore(end) && out.size < 2000)
                }
            }
        } catch (_: Exception) {
        }
        return out
    }

    /** The phone's calendars, holiday ones first. */
    fun calendars(c: Context): List<Calendar> {
        if (!allowed(c)) return emptyList()
        val out = ArrayList<Calendar>()
        try {
            c.contentResolver.query(
                CalendarContract.Calendars.CONTENT_URI,
                arrayOf(CalendarContract.Calendars._ID, CalendarContract.Calendars.CALENDAR_DISPLAY_NAME, CalendarContract.Calendars.ACCOUNT_NAME),
                null, null, null,
            )?.use { cur ->
                while (cur.moveToNext()) out.add(Calendar(cur.getLong(0), cur.getString(1).orEmpty().ifBlank { "?" }, cur.getString(2).orEmpty()))
            }
        } catch (_: Exception) {
        }
        return out.sortedWith(compareBy({ if (it.name.contains("holiday", true)) 0 else 1 }, { it.name.lowercase() }))
    }
}
