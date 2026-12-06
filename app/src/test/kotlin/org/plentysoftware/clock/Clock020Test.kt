package org.plentysoftware.clock

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** 0.20.0: Home Assistant scenes on alarms, settings from elsewhere, sharing, and the week's first day. */
class Clock020Test {
    private fun newStore(): ClockStore = ClockStore.onFile(File(Files.createTempDirectory("clock").toFile(), "clock.json"))

    // ---------------------------------------------------------------- an alarm's Home Assistant scene

    @Test fun anAlarmsSceneGoesThroughJson() {
        val a = ClockStore.Alarm(id = "x", scene = "scene.wake_up", sceneName = "Wake up")
        val back = ClockStore.fromJson(ClockStore.itemJson(a)) as ClockStore.Alarm
        assertEquals("scene.wake_up", back.scene)
        assertEquals("Wake up", back.sceneName)
    }

    @Test fun onlyLightsScenesScriptsAndSwitchesAreKept() {
        for (bad in listOf("lock.front_door", "scene.", "scene.Wake Up", "alarm_control_panel.house", "scene.x/../y", "climate.heater")) {
            val o = JSONObject().put("kind", "alarm").put("id", "a").put("scene", bad).put("sceneName", "Sneaky")
            val a = ClockStore.fromJson(o) as ClockStore.Alarm
            assertEquals(bad, "", a.scene)
            assertEquals(bad, "", a.sceneName)
        }
        for (good in listOf("scene.bedtime", "light.bedroom_lamp", "script.coffee", "switch.blinds_2")) assertTrue(good, ClockStore.okEntity(good))
    }

    @Test fun anOldAlarmHasNoScene() {
        val a = ClockStore.fromJson(JSONObject().put("kind", "alarm").put("id", "old").put("hour", 6)) as ClockStore.Alarm
        assertEquals("", a.scene)
    }

    // ---------------------------------------------------------------- settings from another phone or a file

    @Test fun onlyClocksOwnSettingsWithSensibleValuesAreTaken() {
        assertEquals(true, ClockPrefs.accept("readout", true))
        assertNull(ClockPrefs.accept("readout", "yes"))
        assertEquals(30, ClockPrefs.accept("snooze", 30))
        assertEquals(60, ClockPrefs.accept("snooze", 5000))
        assertEquals(1, ClockPrefs.accept("snooze", -3L))
        assertEquals("tap", ClockPrefs.accept("stop_by", "tap"))
        assertNull(ClockPrefs.accept("stop_by", "dance"))
        assertNull(ClockPrefs.accept("ha", "anything"))
        assertEquals("scene.wake_up,light.lamp", ClockPrefs.accept("ha_lights", "scene.wake_up,light.lamp"))
        assertNull(ClockPrefs.accept("ha_lights", "lock.front_door"))
        assertNull(ClockPrefs.accept("weather_lat", "200"))
        assertEquals("-19.3", ClockPrefs.accept("weather_lat", "-19.3"))
        assertNull(ClockPrefs.accept("paused_until", "soon"))
        assertEquals("2027-01-02", ClockPrefs.accept("paused_until", "2027-01-02"))
        assertNull(ClockPrefs.accept("readout_name", "Line\nbreak"))
        assertNull(ClockPrefs.accept("alarm_sound", "https://example.com/loud.mp3"))
        assertNull(ClockPrefs.accept("something_new", true))
    }

    // ---------------------------------------------------------------- share with someone

    @Test fun aSharedAlarmLeavesThisPhonesOwnThingsOut() {
        val a = ClockStore.Alarm(id = "mine", hour = 6, minute = 30, days = setOf(1, 2, 3, 4, 5), label = "Work", sound = "content://media/1",
            soundName = "Bells", group = "g1", scene = "scene.wake_up", sceneName = "Wake up", on = false, rev = 12)
        val payload = ClockShare.payload(listOf(a))
        assertTrue(ClockShare.isShared(payload.toString()))
        val item = payload.getJSONArray("items").getJSONObject(0)
        assertFalse(item.getString("id") == "mine")
        assertEquals("", item.getString("sound"))
        assertEquals("", item.getString("group"))
        assertEquals("", item.getString("scene"))
        assertTrue(item.getBoolean("on"))
        assertFalse(item.has("rev"))
    }

    @Test fun aSharedAlarmIsAddedOnceOnTheOtherPhone() {
        val s = newStore()
        val before = s.alarms().size
        val text = ClockShare.payload(listOf(ClockStore.Alarm(hour = 5, minute = 45, label = "Gym"))).toString()
        assertEquals(1, s.importJson(JSONObject(text)))
        assertEquals(before + 1, s.alarms().size)
        // the same alarm shared again isn't doubled
        assertEquals(0, s.importJson(JSONObject(ClockShare.payload(listOf(ClockStore.Alarm(hour = 5, minute = 45, label = "Gym"))).toString())))
        assertEquals(before + 1, s.alarms().size)
    }

    @Test fun otherTextIsNotTakenForAShare() {
        assertFalse(ClockShare.isShared("BEGIN:VCARD"))
        assertFalse(ClockShare.isShared("{\"app\":\"notes\",\"items\":[]}"))
        assertFalse(ClockShare.isShared("{\"app\":\"clock\"}"))
    }

    // ---------------------------------------------------------------- Format's first day of the week

    @Test fun theWeekStartsOnTheDayFormatSays() {
        assertEquals(listOf(1, 2, 3, 4, 5, 6, 7), ClockFormat.weekFrom(java.util.Calendar.MONDAY))
        assertEquals(listOf(7, 1, 2, 3, 4, 5, 6), ClockFormat.weekFrom(java.util.Calendar.SUNDAY))
        assertEquals(listOf(6, 7, 1, 2, 3, 4, 5), ClockFormat.weekFrom(java.util.Calendar.SATURDAY))
    }
}
