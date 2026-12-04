package org.plentysoftware.clock

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.SharedPreferences
import androidx.core.content.ContextCompat
import androidx.core.os.UserManagerCompat
import org.json.JSONArray
import java.io.File

/**
 * Alarms that ring after the phone restarts, even before it's unlocked ("direct boot").
 *
 * Until the first unlock after a restart, Android only lets an app read its "device storage", not its usual
 * storage. So:
 * - Clock's small settings files (sounds, snooze, Silence after, the timers, the stopwatch, when each alarm is set
 *   for, snoozes) live in device storage. They're moved there once, the first time this version runs unlocked.
 * - The alarm list stays in the usual storage (with Plenty Connect, the recycle bin and the rest), and a copy of
 *   just the alarms is kept in device storage whenever it changes ([saveCopy]): what's needed to set and ring
 *   them while locked. A one-off alarm that rings while locked is turned off in the real list after unlock
 *   ([afterUnlock]).
 * - The usual ringing screen needs the app's look and settings, which aren't readable while locked, so a plainer
 *   one rings then ([LockedRingActivity]), in the colours last seen ([Look]).
 */
object Locked {
    /** The settings files that live in device storage. */
    private val MOVED = listOf("plenty_clock", "plenty_clock_set", "plenty_clock_snooze", "plenty_clock_timers", "plenty_clock_stopwatch")
    private const val STATE = "plenty_clock_locked"
    private const val COPY = "alarms-locked.json"

    @Volatile private var moved = false

    /** The phone has been unlocked since it started (the usual storage can be read). */
    fun unlocked(c: Context) = UserManagerCompat.isUserUnlocked(c)

    fun device(c: Context): Context {
        val app = c.applicationContext ?: c
        return if (app.isDeviceProtectedStorage) app else app.createDeviceProtectedStorageContext()
    }

    /** One of Clock's small settings files, in device storage (moved there the first time, when unlocked). */
    fun prefs(c: Context, name: String): SharedPreferences {
        if (!moved && unlocked(c)) moveOnce(c)
        return device(c).getSharedPreferences(name, Context.MODE_PRIVATE)
    }

    @Synchronized
    private fun moveOnce(c: Context) {
        if (moved) return
        val d = device(c)
        val state = d.getSharedPreferences(STATE, Context.MODE_PRIVATE)
        if (!state.getBoolean("moved", false)) {
            val from = c.applicationContext ?: c
            for (name in MOVED) {
                try {
                    d.moveSharedPreferencesFrom(from, name)
                } catch (_: Exception) {
                }
            }
            state.edit().putBoolean("moved", true).commit()
        }
        moved = true
    }

    // ---------------------------------------------------------------- the alarms' copy

    /** The alarms, copied to device storage after every change (only the alarms: not timers, cities or the bin). */
    fun saveCopy(c: Context, alarms: List<ClockStore.Alarm>) {
        try {
            val arr = JSONArray()
            alarms.forEach { arr.put(ClockStore.data(it).put("id", it.id)) }
            synchronized(this) {
                val dir = device(c).filesDir
                val tmp = File(dir, "$COPY.tmp")
                tmp.writeText(arr.toString())
                tmp.renameTo(File(dir, COPY))
            }
        } catch (_: Exception) {
        }
    }

    /** The alarms as last copied, with any change made while locked (a one-off that rang is off). */
    fun alarms(c: Context): List<ClockStore.Alarm> {
        val off = state(c).getStringSet("rang_off", emptySet())!!
        return try {
            val arr = JSONArray(File(device(c).filesDir, COPY).readText())
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.getJSONObject(i)
                (ClockStore.fromJson(o, o.optString("id")) as? ClockStore.Alarm)?.takeIf { it.id.isNotEmpty() }
            }.map { if (it.id in off) it.copy(on = false) else it }
        } catch (_: Exception) {
            emptyList()
        }
    }

    fun alarm(c: Context, id: String) = alarms(c).firstOrNull { it.id == id }

    private fun state(c: Context) = device(c).getSharedPreferences(STATE, Context.MODE_PRIVATE)

    /** A one-off alarm rang while locked: off now, and in the real list once unlocked. */
    fun rangOnce(c: Context, id: String) {
        val s = state(c)
        s.edit().putStringSet("rang_off", s.getStringSet("rang_off", emptySet())!! + id).commit()
    }

    /** Unlocked: what changed while locked goes into the real list. */
    fun afterUnlock(c: Context) {
        val s = state(c)
        val off = s.getStringSet("rang_off", emptySet())!!
        if (off.isEmpty()) return
        val store = ClockStore.get(c)
        store.together {
            off.forEach { id -> store.alarm(id)?.takeIf { it.days.isEmpty() && it.on }?.let { store.put(it.copy(on = false, skipUntil = 0)) } }
        }
        s.edit().remove("rang_off").commit()
    }

    /** Runs [then] once, when the phone is unlocked (for a start made while it was still locked). */
    fun whenUnlocked(c: Context, then: () -> Unit) {
        val app = c.applicationContext ?: c
        val r = object : BroadcastReceiver() {
            override fun onReceive(context: Context, intent: Intent) {
                try {
                    app.unregisterReceiver(this)
                } catch (_: Exception) {
                }
                then()
            }
        }
        ContextCompat.registerReceiver(app, r, IntentFilter(Intent.ACTION_USER_UNLOCKED), ContextCompat.RECEIVER_NOT_EXPORTED)
        // unlocked in the meantime
        if (unlocked(app)) {
            try {
                app.unregisterReceiver(r)
            } catch (_: Exception) {
            }
            then()
        }
    }

    // ---------------------------------------------------------------- the ringing screen's look

    /** The ringing screen's colours: worked out from the app's look while unlocked, kept for the locked one. */
    data class Look(val bar: Int, val accent: Int, val cornerDp: Float = 36f) {
        fun corner(c: Context) = cornerDp * c.resources.displayMetrics.density
    }

    /** Clock's usual look, until it's been seen once. */
    val DEFAULT = Look(bar = 0xFF37474F.toInt(), accent = 0xFFFFC107.toInt())

    fun saveLook(c: Context, look: Look) {
        val s = state(c)
        if (s.getInt("bar", 0) != look.bar || s.getInt("accent", 0) != look.accent || s.getFloat("corner", -1f) != look.cornerDp) {
            s.edit().putInt("bar", look.bar).putInt("accent", look.accent).putFloat("corner", look.cornerDp).apply()
        }
    }

    fun look(c: Context): Look {
        val s = state(c)
        if (!s.contains("bar")) return DEFAULT
        return Look(s.getInt("bar", DEFAULT.bar), s.getInt("accent", DEFAULT.accent), s.getFloat("corner", 36f))
    }
}
