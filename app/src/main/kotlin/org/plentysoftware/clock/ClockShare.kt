package org.plentysoftware.clock

import android.app.Activity
import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/**
 * Share with someone: an alarm or a world clock, given once to someone else's phone (Send once: a QR code their
 * Plenty Clock scans, over Wi-Fi from this phone if it's too big for the code, or Android's share sheet as plain
 * words). Nothing goes through a server. What's given is the alarm itself (time, days, label, kind and how it wakes
 * you), never this phone's own things: not its sound (a sound on this phone), its group or its Home Assistant scene.
 */
object ClockShare {
    /** The text a Plenty Clock reads back ([read]). */
    fun payload(items: List<ClockStore.Item>): JSONObject {
        val arr = JSONArray()
        items.mapNotNull { given(it) }.forEach { arr.put(ClockStore.itemJson(it, meta = false)) }
        return JSONObject().put("app", "clock").put("v", 1).put("shared", true).put("items", arr)
    }

    /** What's given of [item]: a new id (the other phone's own), and nothing about this phone. */
    fun given(item: ClockStore.Item): ClockStore.Item? = when (item) {
        is ClockStore.Alarm -> item.copy(
            id = UUID.randomUUID().toString(), sound = "", soundName = "", group = "", scene = "", sceneName = "",
            on = true, setAt = System.currentTimeMillis(), skipUntil = 0, rev = 0, dirty = true, deleted = false,
        )
        is ClockStore.City -> item.copy(id = UUID.randomUUID().toString(), order = 0, rev = 0, dirty = true, deleted = false)
        is ClockStore.TimerPreset -> item.copy(id = UUID.randomUUID().toString(), sound = "", soundName = "", rev = 0, dirty = true, deleted = false)
        else -> null
    }

    /** Whether [text] is something [payload] made (scanned from another phone's code). */
    fun isShared(text: String): Boolean = try {
        val o = JSONObject(text.trim())
        o.optString("app") == "clock" && o.optJSONArray("items") != null
    } catch (_: Exception) {
        false
    }

    /** The same in words, for the share sheet (a message, an email). */
    fun words(c: Context, items: List<ClockStore.Item>): String = items.joinToString("\n") { item ->
        when (item) {
            is ClockStore.Alarm -> c.getString(R.string.clk_share_alarm_words, ClockFormat.time(c, timeToday(item.hour, item.minute)),
                Alarms.daysText(c, item.copy(on = true)) + (if (item.label.isNotBlank()) " · " + item.label else ""))
            is ClockStore.City -> c.getString(R.string.clk_share_city_words, item.name, Zones.offsetText(c, item.zone))
            is ClockStore.TimerPreset -> c.getString(R.string.clk_share_timer_words, item.label.ifBlank { c.getString(R.string.clk_timer) }, item.seconds / 60, item.seconds % 60)
            else -> ""
        }
    }

    private fun timeToday(h: Int, m: Int) = java.time.LocalDate.now().atTime(h, m).atZone(java.time.ZoneId.systemDefault()).toInstant().toEpochMilli()

    fun send(activity: Activity, items: List<ClockStore.Item>) {
        if (items.isEmpty() || activity.isFinishing || activity.isDestroyed) return
        val title = when (val first = items.first()) {
            is ClockStore.Alarm -> first.label.ifBlank { activity.getString(R.string.clk_alarm) }
            is ClockStore.City -> first.name
            is ClockStore.TimerPreset -> first.label.ifBlank { activity.getString(R.string.clk_timer) }
            else -> activity.getString(R.string.app_launcher_name)
        }
        try {
            org.plentysoftware.share.SendOnce(activity, title, payload(items).toString(), shareText = words(activity, items))
        } catch (_: Exception) {
        }
    }
}
