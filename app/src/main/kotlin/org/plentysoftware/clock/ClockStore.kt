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
class ClockStore private constructor(context: Context) {
    private val app = context.applicationContext
    private val file = File(context.applicationContext.filesDir, "clock.json")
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
        synchronized(this) { items[id] }?.takeIf { !it.deleted }?.let { old ->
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

    /** What came from the server: replaces the copy here, unless this phone changed it since (the next sync sends ours). */
    fun fromServer(item: Item?, id: String, rev: Long, deleted: Boolean) {
        synchronized(this) {
            val here = items[id]
            if (here != null && here.dirty && here.rev < rev && !deleted) {
                // both changed: the server keeps the replaced copy; ours goes up next, on top of this rev
                items[id] = here.copyMeta(rev = rev)
                return@synchronized
            }
            if (deleted) items.remove(id) else if (item != null) items[id] = item.copyMeta(rev = rev, dirty = false, deleted = false)
        }
        save()
    }

    fun markSent(id: String, rev: Long) {
        synchronized(this) {
            val here = items[id] ?: return
            if (here.deleted) items.remove(id) else items[id] = here.copyMeta(rev = rev, dirty = false)
        }
        save(notify = false)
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
                val it = fromJson(arr.getJSONObject(i)) ?: continue
                if (it.deleted || items.containsKey(it.id)) continue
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
            for (i in 0 until arr.length()) fromJson(arr.getJSONObject(i))?.let { items[it.id] = it }
        } catch (_: Exception) {
        }
    }

    /** A new phone starts with a few timers and its own city. */
    private fun seed() {
        listOf(60 to "", 300 to "", 600 to "", 420 to "Eggs").forEach { (s, l) -> TimerPreset(label = l, seconds = s).let { items[it.id] = it } }
        save(notify = false)
    }

    private fun save(notify: Boolean = true) {
        try {
            val tmp = File(file.parentFile, "clock.json.tmp")
            tmp.writeText(toJson().toString())
            tmp.renameTo(file)
        } catch (_: Exception) {
        }
        if (notify) synchronized(listeners) { listeners.toList() }.forEach { it() }
    }

    companion object {
        const val BIN = "clock"
        @Volatile private var instance: ClockStore? = null
        fun get(context: Context) = instance ?: synchronized(this) { instance ?: ClockStore(context).also { instance = it } }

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
                        label = o.optString("label"), on = o.optBoolean("on", true), sound = o.optString("sound"),
                        soundName = o.optString("soundName"), vibrate = o.optBoolean("vibrate", true), snooze = o.optInt("snooze"),
                        setAt = o.optLong("setAt", System.currentTimeMillis()), skipUntil = o.optLong("skipUntil"),
                        rev = rev, dirty = dirty, deleted = deleted,
                    )
                }
                "timer" -> TimerPreset(id = id, label = o.optString("label"), seconds = o.optInt("seconds", 300).coerceIn(1, 100 * 3600), rev = rev, dirty = dirty, deleted = deleted)
                "city" -> {
                    val zone = o.optString("zone")
                    if (zone.isEmpty()) null else City(id = id, zone = zone, name = o.optString("name").ifEmpty { Zones.cityName(zone) }, order = o.optInt("order"), rev = rev, dirty = dirty, deleted = deleted)
                }
                else -> null
            }
        }
    }
}

/** Plenty Clock's own settings. */
class ClockPrefs(context: Context) {
    private val p = context.getSharedPreferences("plenty_clock", Context.MODE_PRIVATE)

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
