package org.plentysoftware.clock

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID

/**
 * Everything Plenty Clock keeps: alarms, saved timers and world clocks. One JSON file in the app's own storage,
 * written whole after each change. Each thing carries what Plenty Connect needs (rev, and whether it changed
 * here since the last sync), so the same alarms come back on a new phone.
 */
class ClockStore private constructor(private val app: Context?, private val file: File) {
    private val items = LinkedHashMap<String, Item>()
    private val listeners = ArrayList<() -> Unit>()

    sealed class Item {
        abstract val id: String
        abstract val rev: Long
        abstract val dirty: Boolean
        abstract val deleted: Boolean
        abstract fun copyMeta(rev: Long = this.rev, dirty: Boolean = this.dirty, deleted: Boolean = this.deleted): Item
    }

    /** [days]: 1 (Monday) to 7 (Sunday); none means once, at the next [hour]:[minute]. */
    data class Alarm(
        override val id: String = UUID.randomUUID().toString(),
        val hour: Int = 7,
        val minute: Int = 0,
        val days: Set<Int> = emptySet(),
        val label: String = "",
        val on: Boolean = true,
        /** A ringtone's address, or "" for the app's default sound. */
        val sound: String = "",
        val soundName: String = "",
        val vibrate: Boolean = true,
        /** Snooze minutes; 0 uses the app's setting. */
        val snooze: Int = 0,
        /** When a one-off alarm was set, so it rings once, at the next time after this. */
        val setAt: Long = System.currentTimeMillis(),
        /** Skip the next ring only (until this time). */
        val skipUntil: Long = 0,
        override val rev: Long = 0,
        override val dirty: Boolean = true,
        override val deleted: Boolean = false,
    ) : Item() {
        override fun copyMeta(rev: Long, dirty: Boolean, deleted: Boolean) = copy(rev = rev, dirty = dirty, deleted = deleted)
    }

    data class TimerPreset(
        override val id: String = UUID.randomUUID().toString(),
        val label: String = "",
        val seconds: Int = 300,
        override val rev: Long = 0,
        override val dirty: Boolean = true,
        override val deleted: Boolean = false,
    ) : Item() {
        override fun copyMeta(rev: Long, dirty: Boolean, deleted: Boolean) = copy(rev = rev, dirty = dirty, deleted = deleted)
    }

    data class City(
        override val id: String = UUID.randomUUID().toString(),
        val zone: String,
        val name: String,
        val order: Int = 0,
        override val rev: Long = 0,
        override val dirty: Boolean = true,
        override val deleted: Boolean = false,
    ) : Item() {
        override fun copyMeta(rev: Long, dirty: Boolean, deleted: Boolean) = copy(rev = rev, dirty = dirty, deleted = deleted)
    }

    init {
        load()
    }

    // ---------------------------------------------------------------- reading

    fun alarms(): List<Alarm> = synchronized(this) { items.values.filterIsInstance<Alarm>().filterNot { it.deleted } }
        .sortedWith(compareBy({ it.hour }, { it.minute }))

    fun presets(): List<TimerPreset> = synchronized(this) { items.values.filterIsInstance<TimerPreset>().filterNot { it.deleted } }
        .sortedBy { it.seconds }

    fun cities(): List<City> = synchronized(this) { items.values.filterIsInstance<City>().filterNot { it.deleted } }
        .sortedWith(compareBy({ it.order }, { it.name }))

    fun alarm(id: String) = synchronized(this) { items[id] as? Alarm }?.takeIf { !it.deleted }

    fun allRaw(): List<Item> = synchronized(this) { items.values.toList() }

    // ---------------------------------------------------------------- changing (marked to send)

    fun put(item: Item) {
        synchronized(this) { items[item.id] = item.copyMeta(dirty = true, deleted = false) }
        save()
    }

    /** Deleting: a copy goes to the recycle bin for 30 days first. */
    fun delete(id: String) {
        if (app != null) synchronized(this) { items[id] }?.takeIf { !it.deleted }?.let { old ->
            val (title, detail) = when (old) {
                is Alarm -> (old.label.ifBlank { app.getString(R.string.clk_alarm) }) to "%d:%02d".format(old.hour, old.minute)
                is TimerPreset -> (old.label.ifBlank { app.getString(R.string.clk_timer) }) to "${old.seconds / 60} min"
                is City -> old.name to app.getString(R.string.clk_world)
            }
            try {
                org.plentysoftware.bin.PlentyBin.put(app, BIN, title, detail, itemJson(old, meta = false).toString())
            } catch (_: Exception) {
            }
        }
        synchronized(this) {
            val old = items[id] ?: return
            // never sent: just forget it
            if (old.rev == 0L) items.remove(id) else items[id] = old.copyMeta(dirty = true, deleted = true)
        }
        save()
    }

    // ---------------------------------------------------------------- sync

    /**
     * What came from the server: replaces the copy here, unless this phone changed it since (the next sync sends
     * ours, on top of the server's, so the last change wins). A delete from another phone doesn't take away a change
     * made here since: that change goes up and puts it back.
     *
     * Something new from the server that's the same as something made here and never sent (the timers a new
     * install starts with, an alarm set again by hand after a reinstall) takes its place, so nothing is doubled.
     */
    fun fromServer(item: Item?, id: String, rev: Long, deleted: Boolean) {
        synchronized(this) {
            val here = items[id]
            if (here != null && here.dirty && here.rev < rev) {
                // both changed: ours goes up next, on top of this rev
                items[id] = here.copyMeta(rev = rev)
                return@synchronized
            }
            if (deleted) {
                items.remove(id)
                return@synchronized
            }
            if (item == null) return@synchronized
            var incoming = item.copyMeta(rev = rev, dirty = false, deleted = false)
            if (here == null) {
                unsentTwin(incoming)?.let { twin ->
                    items.remove(twin.id)
                    incoming = merged(incoming, twin)
                }
            }
            items[id] = incoming
        }
        save()
    }

    /**
     * Sent: the server's rev. Still marked to send if it changed here while it was on its way (the copy sent isn't
     * the copy here now), so that change isn't lost.
     */
    fun markSent(id: String, rev: Long, sent: Item? = null) {
        synchronized(this) {
            val here = items[id] ?: return
            val same = sent == null || (here.deleted == sent.deleted && (here.deleted || sameData(here, sent)))
            when {
                !same -> items[id] = here.copyMeta(rev = maxOf(here.rev, rev))
                here.deleted -> items.remove(id)
                else -> items[id] = here.copyMeta(rev = rev, dirty = false)
            }
        }
        save(notify = false)
    }

    /** A thing made here and never sent that's the same as [item] (see [sameThing]). */
    private fun unsentTwin(item: Item): Item? =
        items.values.firstOrNull { it.id != item.id && it.rev == 0L && !it.deleted && sameThing(it, item) }

    /** Two copies of the same thing made one: the server's, still on if ours was on (an alarm must not go quiet). */
    private fun merged(server: Item, ours: Item): Item {
        if (server is Alarm && ours is Alarm && ours.on && !server.on) {
            return server.copy(on = true, setAt = ours.setAt, skipUntil = 0).copyMeta(dirty = true)
        }
        return server
    }

    // ---------------------------------------------------------------- your own things back (ConnectRestore)

    /** Is there a thing with this id here (named with this install's own name on the server)? */
    fun has(id: String) = synchronized(this) { items.containsKey(id) }

    /**
     * An old install's or old phone's thing, taken over under [newId] (see ClockRestore). It replaces the copy
     * here with its old id (pulled before), or the same thing made here and never sent; otherwise it's added.
     * Returns what it replaced, so it can be put back if the server says no ([putBack]).
     */
    fun takeOver(item: Item, oldId: String, newId: String, rev: Long): Item? {
        val replaced: Item? = synchronized(this) {
            val pulled = items[oldId]?.takeIf { !it.deleted }
            val twin = pulled ?: items.values.firstOrNull { it.rev == 0L && !it.deleted && sameThing(it, item) }
            if (twin != null) items.remove(twin.id)
            var mine = withId(pulled ?: item, newId).copyMeta(rev = rev, dirty = pulled?.dirty ?: false, deleted = false)
            if (pulled == null && twin != null) mine = merged(mine, twin)
            items[newId] = mine
            twin
        }
        save()
        return replaced
    }

    /** The server didn't let this install take it over: back as it was. */
    fun putBack(newId: String, replaced: Item?) {
        synchronized(this) {
            items.remove(newId)
            if (replaced != null) items[replaced.id] = replaced
        }
        save()
    }

    /** The same alarm (time, days and label), saved timer (length and label) or city (time zone). */
    fun sameThing(a: Item, b: Item): Boolean = when {
        a is Alarm && b is Alarm -> a.hour == b.hour && a.minute == b.minute && a.days == b.days && a.label.trim() == b.label.trim()
        a is TimerPreset && b is TimerPreset -> a.seconds == b.seconds && a.label.trim() == b.label.trim()
        a is City && b is City -> a.zone == b.zone
        else -> false
    }

    private fun sameData(a: Item, b: Item) = data(a).toString() == data(b).toString()

    private fun withId(item: Item, id: String): Item = when (item) {
        is Alarm -> item.copy(id = id)
        is TimerPreset -> item.copy(id = id)
        is City -> item.copy(id = id)
    }

    /** After leaving a server: everything here is sent again next time. */
    fun forgetServer() {
        synchronized(this) {
            items.entries.removeAll { it.value.deleted }
            items.replaceAll { _, v -> v.copyMeta(rev = 0, dirty = true) }
        }
        save(notify = false)
    }

    // ---------------------------------------------------------------- listeners

    fun onChange(l: () -> Unit) = synchronized(listeners) { listeners.add(l) }
    fun removeListener(l: () -> Unit) = synchronized(listeners) { listeners.remove(l) }

    // ---------------------------------------------------------------- JSON

    fun toJson(includeMeta: Boolean = true): JSONObject {
        val arr = JSONArray()
        synchronized(this) { items.values.filter { includeMeta || !it.deleted }.forEach { arr.put(itemJson(it, includeMeta)) } }
        return JSONObject().put("app", "clock").put("v", 1).put("items", arr)
    }

    fun importJson(o: JSONObject): Int {
        val arr = o.optJSONArray("items") ?: return 0
        var n = 0
        synchronized(this) {
            for (i in 0 until arr.length()) {
                val it = (try { fromJson(arr.getJSONObject(i)) } catch (_: Exception) { null }) ?: continue
                // already here (the same id, or the same thing: a backup brought in on top of a new install's timers)
                if (it.deleted || items.containsKey(it.id) || items.values.any { o -> !o.deleted && sameThing(o, it) }) continue
                items[it.id] = it.copyMeta(rev = 0, dirty = true)
                n++
            }
        }
        save()
        return n
    }

    private fun load() {
        try {
            if (!file.exists()) {
                seed()
                return
            }
            val arr = JSONObject(file.readText()).optJSONArray("items") ?: return
            for (i in 0 until arr.length()) {
                try {
                    fromJson(arr.getJSONObject(i))?.let { items[it.id] = it }
                } catch (_: Exception) {
                }
            }
        } catch (_: Exception) {
        }
    }

    /** A new phone starts with a few timers and its own city. */
    private fun seed() {
        listOf(60 to "", 300 to "", 600 to "", 420 to "Eggs").forEach { (s, l) -> TimerPreset(label = l, seconds = s).let { items[it.id] = it } }
        save(notify = false)
    }

    /** Inside [together] on this thread: how deep, and whether a save (and telling the listeners) is waiting. */
    private class Held(var depth: Int = 0, var save: Boolean = false, var notify: Boolean = false)
    private val held = ThreadLocal.withInitial { Held() }

    /**
     * Many changes at once (a sync, a restore): the file is written and Android's alarms set once, at the end, not
     * for each. Only on this thread: a change made on the screen meanwhile is saved and set straight away.
     */
    fun <T> together(block: () -> T): T {
        val h = held.get()
        h.depth++
        try {
            return block()
        } finally {
            h.depth--
            if (h.depth == 0 && h.save) {
                val notify = h.notify
                h.save = false
                h.notify = false
                save(notify)
            }
        }
    }

    private fun save(notify: Boolean = true) {
        val h = held.get()
        if (h.depth > 0) {
            h.save = true
            h.notify = h.notify || notify
            return
        }
        // one writer at a time (a sync and the screen can save together)
        try {
            synchronized(file) {
                val tmp = File(file.parentFile, "clock.json.tmp")
                tmp.writeText(synchronized(this) { toJson().toString() })
                tmp.renameTo(file)
            }
        } catch (_: Exception) {
        }
        // the alarms' copy for ringing before the phone is unlocked after a restart
        if (app != null) Locked.saveCopy(app, alarms())
        if (notify) synchronized(listeners) { listeners.toList() }.forEach { it() }
    }

    companion object {
        const val BIN = "clock"

        /** The longest label kept (an alarm's, a timer's or a city's name). */
        const val MAX_LABEL = 100

        /**
         * A sound from a backup or another phone: a sound on the phone (content: or android.resource:), a ringtone
         * file of Android's own, or Plenty Music. Anything else (a web address, a file of some app's) rings the
         * usual sound instead.
         */
        fun safeSound(sound: String?): String {
            val s = sound?.trim().orEmpty()
            if (s.isEmpty() || s.length > 2000) return ""
            val ok = s.startsWith("content://") || s.startsWith("android.resource://") || s.startsWith(WakeMusic.PREFIX) ||
                (s.startsWith("file:///system/media/") && !s.contains(".."))
            return if (ok) s else ""
        }
        @Volatile private var instance: ClockStore? = null
        fun get(context: Context) = instance ?: synchronized(this) {
            instance ?: context.applicationContext.let { ClockStore(it, File(it.filesDir, "clock.json")) }.also { instance = it }
        }

        /** A store on its own file, with no recycle bin (the unit tests). */
        internal fun onFile(file: File) = ClockStore(null, file)

        fun data(item: Item): JSONObject = when (item) {
            is Alarm -> JSONObject().put("kind", "alarm").put("hour", item.hour).put("minute", item.minute)
                .put("days", JSONArray(item.days.sorted())).put("label", item.label).put("on", item.on)
                .put("sound", item.sound).put("soundName", item.soundName).put("vibrate", item.vibrate).put("snooze", item.snooze)
                .put("setAt", item.setAt).put("skipUntil", item.skipUntil)
            is TimerPreset -> JSONObject().put("kind", "timer").put("label", item.label).put("seconds", item.seconds)
            is City -> JSONObject().put("kind", "city").put("zone", item.zone).put("name", item.name).put("order", item.order)
        }

        fun itemJson(item: Item, meta: Boolean = true): JSONObject = data(item).put("id", item.id).also {
            if (meta) it.put("rev", item.rev).put("dirty", item.dirty).put("deleted", item.deleted)
        }

        /** An item from its data (from the file, a backup, or the server). */
        fun fromJson(o: JSONObject, id: String = o.optString("id")): Item? {
            if (id.isEmpty()) return null
            val rev = o.optLong("rev")
            val dirty = o.optBoolean("dirty", false)
            val deleted = o.optBoolean("deleted", false)
            return when (o.optString("kind")) {
                "alarm" -> {
                    val d = o.optJSONArray("days")
                    Alarm(
                        id = id, hour = o.optInt("hour", 7).coerceIn(0, 23), minute = o.optInt("minute").coerceIn(0, 59),
                        days = if (d == null) emptySet() else (0 until d.length()).map { d.optInt(it) }.filter { it in 1..7 }.toSet(),
                        label = o.optString("label").take(MAX_LABEL), on = o.optBoolean("on", true), sound = safeSound(o.optString("sound")),
                        soundName = o.optString("soundName").take(MAX_LABEL), vibrate = o.optBoolean("vibrate", true), snooze = o.optInt("snooze"),
                        setAt = o.optLong("setAt", System.currentTimeMillis()), skipUntil = o.optLong("skipUntil"),
                        rev = rev, dirty = dirty, deleted = deleted,
                    )
                }
                "timer" -> TimerPreset(id = id, label = o.optString("label").take(MAX_LABEL), seconds = o.optInt("seconds", 300).coerceIn(1, 100 * 3600), rev = rev, dirty = dirty, deleted = deleted)
                "city" -> {
                    val zone = o.optString("zone")
                    // a time zone this phone knows, or it's left out (a bad one would stop World from drawing)
                    if (zone.isEmpty() || !Zones.known(zone)) null else City(id = id, zone = zone, name = o.optString("name").take(MAX_LABEL).ifEmpty { Zones.cityName(zone) }, order = o.optInt("order"), rev = rev, dirty = dirty, deleted = deleted)
                }
                else -> null
            }
        }
    }
}

/** Plenty Clock's own settings. */
class ClockPrefs(context: Context) {
    // in device storage: read while the phone is still locked after a restart (see Locked)
    private val p = Locked.prefs(context, "plenty_clock")

    var snoozeMinutes: Int
        get() = p.getInt("snooze", 10)
        set(v) = p.edit().putInt("snooze", v).apply()

    /** Stop ringing after this many minutes (0: never). */
    var silenceAfter: Int
        get() = p.getInt("silence_after", 10)
        set(v) = p.edit().putInt("silence_after", v).apply()

    var louderSlowly: Boolean
        get() = p.getBoolean("louder", true)
        set(v) = p.edit().putBoolean("louder", v).apply()

    var alarmSound: String
        get() = p.getString("alarm_sound", "") ?: ""
        set(v) = p.edit().putString("alarm_sound", v).apply()

    var alarmSoundName: String
        get() = p.getString("alarm_sound_name", "") ?: ""
        set(v) = p.edit().putString("alarm_sound_name", v).apply()

    var timerSound: String
        get() = p.getString("timer_sound", "") ?: ""
        set(v) = p.edit().putString("timer_sound", v).apply()

    var timerSoundName: String
        get() = p.getString("timer_sound_name", "") ?: ""
        set(v) = p.edit().putString("timer_sound_name", v).apply()

    /** What the volume buttons do while an alarm rings: "snooze", "stop" or "volume". */
    var volumeButtons: String
        get() = p.getString("volume_buttons", "snooze") ?: "snooze"
        set(v) = p.edit().putString("volume_buttons", v).apply()

    /** The next calendar event at the top of the Alarms tab (off until turned on; needs calendar access). */
    var nextEvent: Boolean
        get() = p.getBoolean("next_event", false)
        set(v) = p.edit().putBoolean("next_event", v).apply()

    var showSeconds: Boolean
        get() = p.getBoolean("seconds", false)
        set(v) = p.edit().putBoolean("seconds", v).apply()

    /** Show this phone's own city at the top of World, as well as the clock. */
    var homeCity: Boolean
        get() = p.getBoolean("home_city", true)
        set(v) = p.edit().putBoolean("home_city", v).apply()

    var tab: String
        get() = p.getString("tab", "alarms") ?: "alarms"
        set(v) = p.edit().putString("tab", v).apply()
}
