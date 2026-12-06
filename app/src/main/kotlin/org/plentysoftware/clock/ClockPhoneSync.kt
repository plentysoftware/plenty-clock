package org.plentysoftware.clock

import android.content.Context
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import org.json.JSONObject
import org.plentysoftware.sync.PlentySyncSource
import java.util.UUID

/**
 * Sync with your other phone, and Sync through a folder (Settings › Plenty Connect › Other ways to sync): your alarms,
 * alarm groups, saved timers, world clocks, saved stopwatch times and Clock's settings, kept the same on your own
 * phones without a server. The records are the ones Plenty Connect gets (collection "alarms"); the last change wins,
 * and something deleted on the other phone goes to the recycle bin here.
 *
 * - Ids: Clock's things keep one id everywhere (on the phone and on the server), so that id is the one other phones
 *   know them by too ([sharedIdOf]): something that also came through Plenty Connect stays one thing.
 * - An alarm's group ("group") names the group's id, renamed on the way by the sync engine like Plenty Connect's.
 * - Settings: one record, "settings", the same on both phones (sounds, the holidays calendar and the Home Assistant
 *   address stay on each phone; the token never leaves it). Plenty Connect's per-phone settings records aren't sent.
 * - Clock's settings live in device storage (alarms ring before the first unlock after a restart): read and written
 *   through [ClockPrefs], which knows where. Nothing is read until the phone has been unlocked ([ready]).
 */
object ClockPhoneSync : PlentySyncSource {
    private const val SETTINGS = "settings"
    private val json = Json { ignoreUnknownKeys = true }

    override val collections = listOf(ClockSync.ALARMS)

    private fun kotlinx(o: JSONObject): JsonObject = json.parseToJsonElement(o.toString()).jsonObject

    override fun records(context: Context, collection: String): Map<String, JsonObject> {
        if (collection != ClockSync.ALARMS) return emptyMap()
        val out = LinkedHashMap<String, JsonObject>()
        ClockStore.get(context).allRaw().filter { !it.deleted && it !is ClockStore.Settings }.forEach { item ->
            out[item.id] = kotlinx(ClockStore.data(item))
        }
        out[SETTINGS] = kotlinx(JSONObject().put("kind", "settings").put("values", ClockSettingsSync.snapshot(context)))
        return out
    }

    override fun write(context: Context, collection: String, localId: String?, data: JsonObject): String? {
        if (collection != ClockSync.ALARMS) return null
        val o = try {
            JSONObject(data.toString())
        } catch (_: Exception) {
            return null
        }
        if (o.optString("kind") == "settings") {
            o.optJSONObject("values")?.let { ClockSettingsSync.apply(context, it) }
            Alarms.schedule(context)
            return SETTINGS
        }
        val id = localId ?: UUID.randomUUID().toString()
        val item = ClockStore.fromJson(o, id) ?: return null
        if (item is ClockStore.Settings) return null
        val store = ClockStore.get(context)
        // the same thing changed: keep the server's rev, so Plenty Connect carries on from it
        val rev = store.allRaw().firstOrNull { it.id == id }?.rev ?: 0
        store.put(item.copyMeta(rev = rev))
        return id
    }

    override fun delete(context: Context, collection: String, localId: String) {
        if (localId == SETTINGS) return
        val store = ClockStore.get(context)
        if (store.allRaw().any { it.id == localId && !it.deleted }) {
            Snooze.cancel(context, localId)
            store.delete(localId)
        }
    }

    override fun sharedIdOf(context: Context, collection: String, localId: String, data: JsonObject): String = localId

    override fun ready(context: Context) = Locked.unlocked(context)

    override fun synced(context: Context, changed: Int) {
        if (changed <= 0) return
        // two phones that started with the same saved timers: made one (the same one kept on both)
        ClockStore.get(context).removeDoubles()
        Alarms.schedule(context)
        ClockWidgets.update(context)
    }
}
