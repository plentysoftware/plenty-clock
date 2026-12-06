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
        /** [STANDARD], or [WAKE]: a wake-up alarm, with a sleep goal, a bedtime reminder and the morning extras. */
        val type: String = STANDARD,
        /** Wake-up alarms: the sleep wanted, in minutes (bedtime is this long before the alarm). */
        val sleepMinutes: Int = 480,
        /** Wake-up alarms: a reminder before bedtime, the nights before it rings. */
        val bedtime: Boolean = true,
        /** A one-off alarm on a set date ("2026-12-19"), or "" for the next time it comes round. */
        val date: String = "",
        /** The alarm group it's in ("" none): a group turned off turns all its alarms off. */
        val group: String = "",
        /** Prove you're awake to stop it: [DEFAULT] (Settings), "off", "type" or "shake". */
        val challenge: String = DEFAULT,
        /** "Are you awake?" a few minutes after stopping: [DEFAULT], "off" or "on". */
        val awake: String = DEFAULT,
        /** Morning read-out after stopping: [DEFAULT] (on for wake-up alarms if it's on in Settings), "off" or "on". */
        val readout: String = DEFAULT,
        /** Don't ring on public holidays (the holidays calendar in Settings). */
        val holidays: Boolean = false,
        /** Home Assistant's wake-up lights before it rings (if they're set up in Settings). */
        val lights: Boolean = true,
        /** The vibration pattern: "" for Settings', or one of [Vibes]. */
        val pattern: String = "",
        /** A Home Assistant scene (or light, script, switch) started when it rings: its entity id, "" for none. */
        val scene: String = "",
        /** That scene's name, as Home Assistant calls it ("Wake up"). */
        val sceneName: String = "",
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
        /** Where it sits among the saved timers (0 first; same order: shortest first). */
        val order: Int = 0,
        /** Starts again by itself each time it rings (until stopped). */
        val repeat: Boolean = false,
        /** Its own sound ("" the timer sound in Settings). */
        val sound: String = "",
        val soundName: String = "",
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

    /** A set of alarms turned on and off together ("Work week", "Night shift"). */
    data class Group(
        override val id: String = UUID.randomUUID().toString(),
        val name: String,
        val on: Boolean = true,
        val order: Int = 0,
        override val rev: Long = 0,
        override val dirty: Boolean = true,
        override val deleted: Boolean = false,
    ) : Item() {
        override fun copyMeta(rev: Long, dirty: Boolean, deleted: Boolean) = copy(rev = rev, dirty = dirty, deleted = deleted)
    }

    /** A stopwatch time saved with its laps ("Morning run"). [laps]: the time at each lap, from the start, in ms. */
    data class SavedTime(
        override val id: String = UUID.randomUUID().toString(),
        val name: String,
        val total: Long,
        val laps: List<Long> = emptyList(),
        val at: Long = System.currentTimeMillis(),
        override val rev: Long = 0,
        override val dirty: Boolean = true,
        override val deleted: Boolean = false,
    ) : Item() {
        override fun copyMeta(rev: Long, dirty: Boolean, deleted: Boolean) = copy(rev = rev, dirty = dirty, deleted = deleted)
    }

    /**
     * Clock's settings, so your other phones and a new phone get them too. One per person: each phone keeps one, and
     * the newest one seen (from any of your phones) is the one used ([ClockSettingsSync]).
     */
    data class Settings(
        override val id: String = UUID.randomUUID().toString(),
        val values: JSONObject = JSONObject(),
        val changed: Long = 0,
        override val rev: Long = 0,
        override val dirty: Boolean = true,
        override val deleted: Boolean = false,
    ) : Item() {
        override fun copyMeta(rev: Long, dirty: Boolean, deleted: Boolean) = copy(rev = rev, dirty = dirty, deleted = deleted)
        override fun equals(other: Any?) = other is Settings && other.id == id && other.changed == changed && other.values.toString() == values.toString() &&
            other.rev == rev && other.dirty == dirty && other.deleted == deleted
        override fun hashCode() = id.hashCode()
    }

    init {
        load()
    }

    // ---------------------------------------------------------------- reading

    fun alarms(): List<Alarm> = synchronized(this) { items.values.filterIsInstance<Alarm>().filterNot { it.deleted } }
        .sortedWith(compareBy({ it.hour }, { it.minute }))

    fun presets(): List<TimerPreset> = synchronized(this) { items.values.filterIsInstance<TimerPreset>().filterNot { it.deleted } }
        .sortedWith(compareBy({ it.order }, { it.seconds }, { it.label }))

    fun groups(): List<Group> = synchronized(this) { items.values.filterIsInstance<Group>().filterNot { it.deleted } }
        .sortedWith(compareBy({ it.order }, { it.name.lowercase() }))

    fun group(id: String) = synchronized(this) { items[id] as? Group }?.takeIf { !it.deleted }

    fun savedTimes(): List<SavedTime> = synchronized(this) { items.values.filterIsInstance<SavedTime>().filterNot { it.deleted } }
        .sortedByDescending { it.at }

    /** Every settings record here: this phone's, and the latest seen from your other phones (see [Settings]). */
    fun settingsRecords(): List<Settings> = synchronized(this) { items.values.filterIsInstance<Settings>().filterNot { it.deleted } }

    /** Forgets a settings record here without sending anything (another phone's, older than one seen since). */
    fun forgetLocally(id: String) {
        synchronized(this) { items.remove(id) }
        save(notify = false)
    }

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
                is Group -> old.name to app.getString(R.string.clk_group)
                is SavedTime -> old.name to Stopwatch.format(old.total)
                is Settings -> null to null
            }
            if (title != null) try {
                org.plentysoftware.bin.PlentyBin.put(app, BIN, title, detail.orEmpty(), itemJson(old, meta = false).toString())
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
            if (incoming is Settings) {
                // the newest settings win: kept (and used) if they're newer than this phone's, otherwise just noted
                items[id] = incoming
                return@synchronized
            }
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
        a is Group && b is Group -> a.name.trim().equals(b.name.trim(), ignoreCase = true)
        a is SavedTime && b is SavedTime -> a.name == b.name && a.total == b.total && a.at == b.at
        else -> false
    }

    /**
     * Copies of the same thing made one: saved timers of the same length and name, cities in the same time zone,
     * groups of the same name, and alarms that are the same in every way. Doubles came from older versions (a new
     * install's starting timers sent before the ones already on the server were seen) and from moving to the new
     * app IDs. The copy kept is the one the server knew first; the others are deleted (not put in the recycle bin:
     * nothing is lost). Alarms in a group that's removed move to the group kept. Returns how many were removed.
     */
    fun removeDoubles(): Int {
        var n = 0
        synchronized(this) {
            val live = items.values.filterNot { it.deleted }
            fun keyOf(i: Item): String? = when (i) {
                is TimerPreset -> "t|${i.seconds}|${i.label.trim().lowercase()}"
                is City -> "c|${i.zone}"
                is Group -> "g|${i.name.trim().lowercase()}"
                is Alarm -> "a|" + data(i.copy(setAt = 0, skipUntil = 0)).toString()
                else -> null
            }
            val groupMoves = HashMap<String, String>()
            live.groupBy { keyOf(it) }.filterKeys { it != null }.values.filter { it.size > 1 }.forEach { same ->
                // the one the server has had longest (sent, lowest rev), else the first made
                val keep = same.sortedWith(compareBy<Item>({ if (it.rev == 0L) 1 else 0 }, { if (it.rev == 0L) Long.MAX_VALUE else it.rev }, { it.id })).first()
                same.filter { it.id != keep.id }.forEach { gone ->
                    if (gone is Group) groupMoves[gone.id] = keep.id
                    if (gone.rev == 0L) items.remove(gone.id) else items[gone.id] = gone.copyMeta(dirty = true, deleted = true)
                    n++
                }
            }
            if (groupMoves.isNotEmpty()) items.values.filterIsInstance<Alarm>().filter { it.group in groupMoves }.forEach { a ->
                items[a.id] = a.copy(group = groupMoves.getValue(a.group), dirty = true)
            }
        }
        if (n > 0) save()
        return n
    }

    private fun sameData(a: Item, b: Item) = data(a).toString() == data(b).toString()

    private fun withId(item: Item, id: String): Item = when (item) {
        is Alarm -> item.copy(id = id)
        is TimerPreset -> item.copy(id = id)
        is City -> item.copy(id = id)
        is Group -> item.copy(id = id)
        is SavedTime -> item.copy(id = id)
        is Settings -> item.copy(id = id)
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
        // a backup (no meta) leaves out the settings records: the backup carries the settings themselves
        synchronized(this) { items.values.filter { includeMeta || (!it.deleted && it !is Settings) }.forEach { arr.put(itemJson(it, includeMeta)) } }
        return JSONObject().put("app", "clock").put("v", 1).put("items", arr)
    }

    fun importJson(o: JSONObject): Int {
        val arr = o.optJSONArray("items") ?: return 0
        var n = 0
        synchronized(this) {
            for (i in 0 until arr.length()) {
                val it = (try { fromJson(arr.getJSONObject(i)) } catch (_: Exception) { null }) ?: continue
                if (it is Settings) continue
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
        listOf(60 to "", 300 to "", 420 to "Eggs", 600 to "").forEachIndexed { i, (s, l) -> TimerPreset(label = l, seconds = s, order = i).let { items[it.id] = it } }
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
        const val STANDARD = "standard"
        const val WAKE = "wake"
        const val DEFAULT = "default"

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

        /** A Home Assistant light, scene, script or switch ("scene.wake_up"), or "" for none. */
        fun okEntity(e: String) = e.isEmpty() || Regex("^(light|scene|script|switch)\\.[a-z0-9_]{1,200}$").matches(e)

        /** A date like 2026-12-19. */
        fun okDate(d: String) = try {
            d.isNotEmpty() && java.time.LocalDate.parse(d) != null
        } catch (_: Exception) {
            false
        }

        /** A store on its own file, with no recycle bin (the unit tests). */
        internal fun onFile(file: File) = ClockStore(null, file)

        fun data(item: Item): JSONObject = when (item) {
            is Alarm -> JSONObject().put("kind", "alarm").put("hour", item.hour).put("minute", item.minute)
                .put("days", JSONArray(item.days.sorted())).put("label", item.label).put("on", item.on)
                .put("sound", item.sound).put("soundName", item.soundName).put("vibrate", item.vibrate).put("snooze", item.snooze)
                .put("setAt", item.setAt).put("skipUntil", item.skipUntil)
                .put("type", item.type).put("sleepMinutes", item.sleepMinutes).put("bedtime", item.bedtime).put("date", item.date)
                .put("group", item.group).put("challenge", item.challenge).put("awake", item.awake).put("readout", item.readout)
                .put("holidays", item.holidays).put("lights", item.lights).put("pattern", item.pattern)
                .put("scene", item.scene).put("sceneName", item.sceneName)
            is TimerPreset -> JSONObject().put("kind", "timer").put("label", item.label).put("seconds", item.seconds)
                .put("order", item.order).put("repeat", item.repeat).put("sound", item.sound).put("soundName", item.soundName)
            is City -> JSONObject().put("kind", "city").put("zone", item.zone).put("name", item.name).put("order", item.order)
            is Group -> JSONObject().put("kind", "group").put("name", item.name).put("on", item.on).put("order", item.order)
            is SavedTime -> JSONObject().put("kind", "laps").put("name", item.name).put("total", item.total).put("laps", JSONArray(item.laps)).put("at", item.at)
            is Settings -> JSONObject().put("kind", "settings").put("values", JSONObject(item.values.toString())).put("changed", item.changed)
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
                        type = o.optString("type", STANDARD).takeIf { it == WAKE } ?: STANDARD,
                        sleepMinutes = o.optInt("sleepMinutes", 480).coerceIn(60, 16 * 60),
                        bedtime = o.optBoolean("bedtime", true),
                        date = o.optString("date").takeIf { okDate(it) } ?: "",
                        group = o.optString("group").take(MAX_LABEL),
                        challenge = o.optString("challenge", DEFAULT).takeIf { it in setOf(DEFAULT, "off", "type", "shake") } ?: DEFAULT,
                        awake = o.optString("awake", DEFAULT).takeIf { it in setOf(DEFAULT, "off", "on") } ?: DEFAULT,
                        readout = o.optString("readout", DEFAULT).takeIf { it in setOf(DEFAULT, "off", "on") } ?: DEFAULT,
                        holidays = o.optBoolean("holidays", false),
                        lights = o.optBoolean("lights", true),
                        pattern = o.optString("pattern").takeIf { it.isEmpty() || it in Vibes.ALL } ?: "",
                        scene = o.optString("scene").takeIf { okEntity(it) } ?: "",
                        sceneName = if (okEntity(o.optString("scene"))) o.optString("sceneName").take(MAX_LABEL) else "",
                        rev = rev, dirty = dirty, deleted = deleted,
                    )
                }
                "timer" -> TimerPreset(
                    id = id, label = o.optString("label").take(MAX_LABEL), seconds = o.optInt("seconds", 300).coerceIn(1, 100 * 3600),
                    order = o.optInt("order"), repeat = o.optBoolean("repeat"), sound = safeSound(o.optString("sound")).takeUnless { WakeMusic.isMusic(it) } ?: "",
                    soundName = o.optString("soundName").take(MAX_LABEL), rev = rev, dirty = dirty, deleted = deleted,
                )
                "group" -> o.optString("name").trim().take(MAX_LABEL).takeIf { it.isNotEmpty() }?.let { name ->
                    Group(id = id, name = name, on = o.optBoolean("on", true), order = o.optInt("order"), rev = rev, dirty = dirty, deleted = deleted)
                }
                "laps" -> {
                    val l = o.optJSONArray("laps")
                    SavedTime(
                        id = id, name = o.optString("name").take(MAX_LABEL), total = o.optLong("total").coerceAtLeast(0),
                        laps = if (l == null) emptyList() else (0 until minOf(l.length(), 1000)).map { l.optLong(it) }.filter { it >= 0 },
                        at = o.optLong("at", System.currentTimeMillis()), rev = rev, dirty = dirty, deleted = deleted,
                    )
                }
                "settings" -> Settings(id = id, values = o.optJSONObject("values") ?: JSONObject(), changed = o.optLong("changed"), rev = rev, dirty = dirty, deleted = deleted)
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
    private val p = Locked.prefs(context, FILE)

    init {
        // The vibration pattern was kept as "pattern" before 0.20.1. The shared rules take any name with "pattern" in it
        // for a lock pattern, so it never went to a new phone, a settings file or your other phones: "vibration" now.
        if (!p.contains("vibration") && p.contains("pattern")) {
            p.edit().putString("vibration", p.getString("pattern", null) ?: Vibes.PULSE).remove("pattern").apply()
        }
    }

    var snoozeMinutes: Int
        get() = int("snooze", 10)
        set(v) = p.edit().putInt("snooze", v).apply()

    /** Stop ringing after this many minutes (0: never). */
    var silenceAfter: Int
        get() = int("silence_after", 10)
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

    private fun str(k: String, d: String) = p.getString(k, d) ?: d
    private fun setStr(k: String, v: String) = p.edit().putString(k, v).apply()
    private fun bool(k: String, d: Boolean) = p.getBoolean(k, d)
    private fun setBool(k: String, v: Boolean) = p.edit().putBoolean(k, v).apply()
    /** A whole-number setting, kept in its range ([INTS]) whatever a settings file or another phone put there. */
    private fun int(k: String, d: Int) = p.getInt(k, d).let { v -> INTS[k]?.let { v.coerceIn(it) } ?: v }
    private fun setInt(k: String, v: Int) = p.edit().putInt(k, v).apply()

    // ---------------------------------------------------------------- ringing

    /** Stopping an alarm: "swipe" (slide to stop; tap to snooze) or "tap". */
    var stopBy: String get() = str("stop_by", "swipe"); set(v) = setStr("stop_by", v)

    /** Bigger words and buttons on the ringing screen. */
    var bigRinging: Boolean get() = bool("big_ringing", false); set(v) = setBool("big_ringing", v)

    /** Turning the phone face down while it rings: "off", "snooze" or "stop". */
    var flip: String get() = str("flip", "off"); set(v) = setStr("flip", v)

    /** Shaking the phone while it rings: "off" or "snooze". */
    var shake: String get() = str("shake", "off"); set(v) = setStr("shake", v)

    /** The vibration pattern alarms use unless they have their own (see [Vibes]). */
    var pattern: String get() = str("vibration", Vibes.PULSE).takeIf { it in Vibes.ALL } ?: Vibes.PULSE; set(v) = setStr("vibration", v)

    /** The most snoozes for one ring (0: as many as you like). */
    var snoozeLimit: Int get() = int("snooze_limit", 0); set(v) = setInt("snooze_limit", v)

    /** Each snooze a little shorter than the one before. */
    var snoozeShorter: Boolean get() = bool("snooze_shorter", false); set(v) = setBool("snooze_shorter", v)

    // ---------------------------------------------------------------- waking up

    /** Prove you're awake to stop an alarm: "off", "type" (type a word) or "shake". */
    var challenge: String get() = str("challenge", "off"); set(v) = setStr("challenge", v)

    /** How many shakes the shake challenge wants. */
    var shakes: Int get() = int("shakes", 30); set(v) = setInt("shakes", v)

    /** "Are you awake?" a few minutes after an alarm is stopped. */
    var awakeCheck: Boolean get() = bool("awake_check", false); set(v) = setBool("awake_check", v)
    var awakeMinutes: Int get() = int("awake_minutes", 3); set(v) = setInt("awake_minutes", v)

    /** The morning read-out after a wake-up alarm is stopped. */
    var readout: Boolean get() = bool("readout", false); set(v) = setBool("readout", v)
    var readoutDate: Boolean get() = bool("readout_date", true); set(v) = setBool("readout_date", v)
    var readoutWeather: Boolean get() = bool("readout_weather", true); set(v) = setBool("readout_weather", v)
    var readoutEvents: Boolean get() = bool("readout_events", true); set(v) = setBool("readout_events", v)
    var readoutTodos: Boolean get() = bool("readout_todos", true); set(v) = setBool("readout_todos", v)
    var readoutQuote: Boolean get() = bool("readout_quote", false); set(v) = setBool("readout_quote", v)
    var readoutAlarms: Boolean get() = bool("readout_alarms", true); set(v) = setBool("readout_alarms", v)
    /** The voice's name ("" the best one on the phone). */
    var readoutVoice: String get() = str("readout_voice", ""); set(v) = setStr("readout_voice", v)
    /** Speaking speed, percent (100 normal). */
    var readoutSpeed: Int get() = int("readout_speed", 95); set(v) = setInt("readout_speed", v)
    /** The name it greets you by ("" none). */
    var readoutName: String get() = str("readout_name", ""); set(v) = setStr("readout_name", v)

    /** Where the weather is for: a place found by name (Open-Meteo), or "" to use Plenty Weather's. */
    var weatherPlace: String get() = str("weather_place", ""); set(v) = setStr("weather_place", v)
    var weatherLat: String get() = str("weather_lat", ""); set(v) = setStr("weather_lat", v)
    var weatherLon: String get() = str("weather_lon", ""); set(v) = setStr("weather_lon", v)

    /** Wake-up alarms: the bedtime reminder this many minutes before bedtime (0: at bedtime). */
    var bedtimeLead: Int get() = int("bedtime_lead", 30); set(v) = setInt("bedtime_lead", v)

    // ---------------------------------------------------------------- before it rings

    /** A notice this many minutes before an alarm, to turn it off early (0: none). */
    var upcoming: Int get() = int("upcoming", 120); set(v) = setInt("upcoming", v)

    /** The calendar holding public holidays (its id; -1 none), and its name. */
    var holidaysCalendar: Long get() = p.getLong("holidays_calendar", -1); set(v) = p.edit().putLong("holidays_calendar", v).apply()
    var holidaysName: String get() = str("holidays_name", ""); set(v) = setStr("holidays_name", v)

    /** All alarms paused until this day ("2027-01-02"; "" not paused). They ring again from that day. */
    var pausedUntil: String get() = str("paused_until", ""); set(v) = setStr("paused_until", v)

    // ---------------------------------------------------------------- timers, stopwatch, bedside

    /** The screen stays on while Clock is open with a timer or the stopwatch running. */
    var keepScreenOn: Boolean get() = bool("keep_screen_on", false); set(v) = setBool("keep_screen_on", v)

    var intervalWork: Int get() = int("interval_work", 40); set(v) = setInt("interval_work", v)
    var intervalRest: Int get() = int("interval_rest", 20); set(v) = setInt("interval_rest", v)
    var intervalRounds: Int get() = int("interval_rounds", 8); set(v) = setInt("interval_rounds", v)

    /** Nightstand: red numbers (kinder on the eyes at night), and how bright (percent). */
    var nightRed: Boolean get() = bool("night_red", true); set(v) = setBool("night_red", v)
    var nightBright: Int get() = int("night_bright", 30); set(v) = setInt("night_bright", v)
    var nightSeconds: Boolean get() = bool("night_seconds", false); set(v) = setBool("night_seconds", v)

    // ---------------------------------------------------------------- Home Assistant

    /** "off", "server" (through Plenty Connect) or "direct" (an address and token on this phone). */
    var ha: String get() = str("ha", "off"); set(v) = setStr("ha", v)
    var haUrl: String get() = str("ha_address", ""); set(v) = setStr("ha_address", v)
    /** Wake-up lights: entity ids (lights, scenes, scripts), comma-separated. */
    var haLights: String get() = str("ha_lights", ""); set(v) = setStr("ha_lights", v)
    var haLead: Int get() = int("ha_lead", 15); set(v) = setInt("ha_lead", v)
    /** Tell Home Assistant when alarms ring, snooze and stop (events it can run automations from). */
    var haEvents: Boolean get() = bool("ha_events", true); set(v) = setBool("ha_events", v)

    fun all(): Map<String, *> = p.all
    fun raw() = p

    companion object {
        /** Clock's settings file, in device storage (see Locked). */
        const val FILE = "plenty_clock"

        /**
         * Every setting in Clock's settings file ("plenty_clock") with its default, the same as the getters above. Given to
         * [org.plentysoftware.settings.PlentySettingsFile.addFile], so a settings file, Move your data or phone sync gives a
         * new phone every setting (each as its kind), not only the ones it has already set. ClockPrefsTest checks it
         * matches the getters and [BOOLS], [INTS] and [TEXTS].
         */
        val DEFAULTS: Map<String, Any> = mapOf(
            // ringing
            "snooze" to 10, "silence_after" to 10, "louder" to true, "volume_buttons" to "snooze", "stop_by" to "swipe",
            "big_ringing" to false, "flip" to "off", "shake" to "off", "vibration" to Vibes.PULSE, "snooze_limit" to 0,
            "snooze_shorter" to false,
            // sounds (this phone's: see THIS_PHONE)
            "alarm_sound" to "", "alarm_sound_name" to "", "timer_sound" to "", "timer_sound_name" to "",
            // waking up
            "challenge" to "off", "shakes" to 30, "awake_check" to false, "awake_minutes" to 3, "readout" to false,
            "readout_date" to true, "readout_weather" to true, "readout_events" to true, "readout_todos" to true,
            "readout_quote" to false, "readout_alarms" to true, "readout_voice" to "", "readout_speed" to 95, "readout_name" to "",
            "weather_place" to "", "weather_lat" to "", "weather_lon" to "", "bedtime_lead" to 30,
            // alarms list and before it rings
            "next_event" to false, "upcoming" to 120, "holidays_calendar" to -1L, "holidays_name" to "", "paused_until" to "",
            // looks, timers, stopwatch, bedside
            "seconds" to false, "home_city" to true, "tab" to "alarms", "keep_screen_on" to false, "interval_work" to 40,
            "interval_rest" to 20, "interval_rounds" to 8, "night_red" to true, "night_bright" to 30, "night_seconds" to false,
            // Home Assistant (the token is kept apart, sealed, and never leaves the phone)
            "ha" to "off", "ha_address" to "", "ha_lights" to "", "ha_lead" to 15, "ha_events" to true,
        )

        /** Settings that stay on this phone: never sent to your other phones (see ClockSettingsSync). */
        val THIS_PHONE = setOf("tab", "ha_address", "alarm_sound", "alarm_sound_name", "timer_sound", "timer_sound_name", "holidays_calendar", "holidays_name")

        /** Clock's whole-number settings and the values they may have (settings from another phone or a file are kept in these). */
        val INTS: Map<String, IntRange> = mapOf(
            "snooze" to 1..60, "silence_after" to 0..60, "snooze_limit" to 0..10, "shakes" to 5..200, "awake_minutes" to 1..30,
            "readout_speed" to 50..200, "bedtime_lead" to 0..120, "upcoming" to 0..1440, "interval_work" to 5..3600,
            "interval_rest" to 0..3600, "interval_rounds" to 1..99, "night_bright" to 1..100, "ha_lead" to 1..120,
        )

        /** Clock's on/off settings. */
        val BOOLS = setOf(
            "louder", "next_event", "seconds", "home_city", "big_ringing", "snooze_shorter", "awake_check", "readout", "readout_date",
            "readout_weather", "readout_events", "readout_todos", "readout_quote", "readout_alarms", "keep_screen_on", "night_red",
            "night_seconds", "ha_events",
        )

        private fun plain(max: Int) = { v: String -> v.length <= max && v.none { it.code < 0x20 } }
        private fun number(range: ClosedFloatingPointRange<Double>) = { v: String -> v.isEmpty() || v.toDoubleOrNull()?.let { it in range } == true }

        /**
         * Clock's text settings and the values each may have: only these are taken from another phone, a settings file
         * or a backup ([org.plentysoftware.settings.PlentySettingsRules.appTextRules] too), so nothing odd can be put in.
         */
        val TEXTS: Map<String, (String) -> Boolean> = mapOf(
            "volume_buttons" to { v -> v in setOf("snooze", "stop", "volume") },
            "stop_by" to { v -> v in setOf("swipe", "tap") },
            "flip" to { v -> v in setOf("off", "snooze", "stop") },
            "shake" to { v -> v in setOf("off", "snooze") },
            "vibration" to { v -> v in Vibes.ALL },
            "challenge" to { v -> v in setOf("off", "type", "shake") },
            "ha" to { v -> v in setOf("off", "server", "direct") },
            "tab" to { v -> v in setOf("alarms", "world", "timer", "stopwatch") },
            "paused_until" to { v -> v.isEmpty() || ClockStore.okDate(v) },
            "weather_lat" to number(-90.0..90.0),
            "weather_lon" to number(-180.0..180.0),
            "ha_lights" to { v -> v.split(',').filter { it.isNotBlank() }.let { l -> l.size <= 20 && l.all { ClockStore.okEntity(it.trim()) } } },
            "readout_voice" to plain(200),
            "readout_name" to plain(40),
            "weather_place" to plain(200),
            "alarm_sound" to { v -> ClockStore.safeSound(v) == v },
            "timer_sound" to { v -> ClockStore.safeSound(v) == v && !WakeMusic.isMusic(v) },
            "alarm_sound_name" to plain(ClockStore.MAX_LABEL),
            "timer_sound_name" to plain(ClockStore.MAX_LABEL),
            "holidays_name" to plain(200),
        )

        /**
         * A setting from somewhere else (another phone, a file), as Clock can use it: a known key with the right kind of
         * value, in range; null for anything else.
         */
        fun accept(key: String, value: Any?): Any? = when {
            key in BOOLS -> value as? Boolean
            key in INTS -> (value as? Number)?.toLong()?.let { n -> INTS.getValue(key).let { r -> n.coerceIn(r.first.toLong(), r.last.toLong()).toInt() } }
            key in TEXTS -> (value as? String)?.takeIf { v -> try { TEXTS.getValue(key)(v) } catch (_: Exception) { false } }
            else -> null
        }
    }
}
