package org.plentysoftware.clock

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** Keeping alarms, timers and cities safe through syncing, restoring and importing: nothing lost, nothing doubled. */
class ClockStoreTest {
    private fun newStore(): ClockStore = ClockStore.onFile(File(Files.createTempDirectory("clock").toFile(), "clock.json"))

    /** A new install starts with 1, 5, 7 ("Eggs") and 10 minute timers, never sent. */
    @Test fun newInstallHasItsStartingTimers() {
        val s = newStore()
        assertEquals(listOf(60, 300, 420, 600), s.presets().map { it.seconds })
        assertTrue(s.presets().all { it.rev == 0L && it.dirty })
    }

    @Test fun theSameTimersFromTheServerAreNotDoubled() {
        val s = newStore()
        // a reinstall joining: the timers the old install sent come down
        s.fromServer(ClockStore.TimerPreset(id = "old-1", seconds = 60), "old-1", 5, false)
        s.fromServer(ClockStore.TimerPreset(id = "old-eggs", seconds = 420, label = "Eggs"), "old-eggs", 6, false)
        assertEquals(4, s.presets().size)
        val one = s.presets().first { it.seconds == 60 }
        assertEquals("old-1", one.id)
        assertEquals(5L, one.rev)
        assertFalse(one.dirty)
        assertEquals("old-eggs", s.presets().first { it.seconds == 420 }.id)
        // only the two never matched are still to send
        assertEquals(2, s.allRaw().count { it.dirty })
    }

    @Test fun somethingNewFromTheServerIsAdded() {
        val s = newStore()
        s.fromServer(ClockStore.Alarm(id = "a1", hour = 6, minute = 30, days = setOf(1, 2, 3, 4, 5), label = "Work"), "a1", 3, false)
        assertEquals(1, s.alarms().size)
        assertFalse(s.alarms()[0].dirty)
    }

    @Test fun anAlarmSetAgainByHandStaysOnWhenItMeetsTheServersCopy() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "mine", hour = 6, minute = 30, days = setOf(1, 2, 3, 4, 5), label = "Work", on = true))
        s.fromServer(ClockStore.Alarm(id = "theirs", hour = 6, minute = 30, days = setOf(1, 2, 3, 4, 5), label = "Work", on = false), "theirs", 9, false)
        val all = s.alarms()
        assertEquals(1, all.size)
        assertEquals("theirs", all[0].id)
        assertTrue("an alarm must not go quiet", all[0].on)
        assertTrue("turned on here: sent next", all[0].dirty)
    }

    @Test fun anAlarmAlreadySentIsNotMergedAway() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "mine", hour = 6, minute = 30, label = "Work"))
        s.markSent("mine", 2)
        s.fromServer(ClockStore.Alarm(id = "other", hour = 6, minute = 30, label = "Work"), "other", 3, false)
        assertEquals(2, s.alarms().size)
    }

    @Test fun aChangeMadeWhileSendingIsStillSent() {
        val s = newStore()
        val first = ClockStore.Alarm(id = "a", hour = 7, minute = 0, label = "Gym")
        s.put(first)
        val sent = s.alarm("a")!!
        // changed while the sync was on its way
        s.put(first.copy(minute = 15))
        s.markSent("a", 4, sent)
        val now = s.alarm("a")!!
        assertEquals(15, now.minute)
        assertTrue(now.dirty)
        assertEquals(4L, now.rev)
    }

    @Test fun sentUnchangedIsNoLongerToSend() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "a", hour = 7, minute = 0))
        s.markSent("a", 4, s.alarm("a"))
        assertFalse(s.alarm("a")!!.dirty)
        assertEquals(4L, s.alarm("a")!!.rev)
    }

    @Test fun aDeleteFromAnotherPhoneDoesNotWipeAChangeMadeHere() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "a", hour = 7, minute = 0))
        s.markSent("a", 2)
        s.put(s.alarm("a")!!.copy(label = "Changed offline"))
        s.fromServer(null, "a", 3, true)
        val a = s.alarm("a")
        assertNotNull(a)
        assertEquals("Changed offline", a!!.label)
        assertTrue(a.dirty)
        assertEquals(3L, a.rev)
    }

    @Test fun aDeleteFromAnotherPhoneRemovesItWhenNotChangedHere() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "a", hour = 7, minute = 0))
        s.markSent("a", 2)
        s.fromServer(null, "a", 3, true)
        assertNull(s.alarm("a"))
    }

    @Test fun aChangeFromAnotherPhoneReplacesTheCopyHere() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "a", hour = 7, minute = 0))
        s.markSent("a", 2)
        s.fromServer(ClockStore.Alarm(id = "a", hour = 8, minute = 0), "a", 3, false)
        assertEquals(8, s.alarm("a")!!.hour)
        assertFalse(s.alarm("a")!!.dirty)
    }

    @Test fun bringingInABackupOnTopOfANewInstallDoesNotDoubleTheTimers() {
        val s = newStore()
        val backup = JSONObject().put("items", JSONArray()
            .put(JSONObject().put("kind", "timer").put("id", "b1").put("seconds", 60).put("label", ""))
            .put(JSONObject().put("kind", "timer").put("id", "b2").put("seconds", 420).put("label", "Eggs"))
            .put(JSONObject().put("kind", "alarm").put("id", "b3").put("hour", 6).put("minute", 0).put("label", "Early"))
            .put(JSONObject().put("kind", "city").put("id", "b4").put("zone", "Europe/London").put("name", "London")))
        assertEquals(2, s.importJson(backup))
        assertEquals(4, s.presets().size)
        assertEquals(1, s.alarms().size)
        assertEquals(1, s.cities().size)
        // the same backup again brings in nothing
        assertEquals(0, s.importJson(backup))
    }

    @Test fun aBrokenEntryInABackupIsLeftOutNotTheWholeBackup() {
        val s = newStore()
        val backup = JSONObject().put("items", JSONArray()
            .put("not an object")
            .put(JSONObject().put("kind", "city").put("id", "x").put("zone", "Not/AZone"))
            .put(JSONObject().put("kind", "alarm").put("id", "ok").put("hour", 99).put("minute", -4)))
        assertEquals(1, s.importJson(backup))
        val a = s.alarm("ok")!!
        assertEquals(23, a.hour)
        assertEquals(0, a.minute)
    }

    @Test fun takingOverAnOldPhonesAlarmReplacesTheCopyPulledBefore() {
        val s = newStore()
        val old = ClockStore.Alarm(id = "dev_old12345.a1", hour = 6, minute = 30, label = "From your old phone")
        s.fromServer(old, old.id, 4, false)
        val replaced = s.takeOver(old, old.id, "dev_new12345.u1", 4)
        assertEquals(old.id, replaced?.id)
        assertNull(s.alarm(old.id))
        assertEquals("From your old phone", s.alarm("dev_new12345.u1")!!.label)
        assertEquals(1, s.alarms().size)
        // the server said no: back as it was
        s.putBack("dev_new12345.u1", replaced)
        assertNull(s.alarm("dev_new12345.u1"))
        assertNotNull(s.alarm(old.id))
    }

    @Test fun takingOverATimerMatchesTheNewInstallsOwn() {
        val s = newStore()
        val old = ClockStore.TimerPreset(id = "dev_old12345.t", seconds = 300)
        val replaced = s.takeOver(old, old.id, "dev_new12345.u2", 7)
        assertNotNull(replaced)
        assertEquals(4, s.presets().size)
        val five = s.presets().first { it.seconds == 300 }
        assertEquals("dev_new12345.u2", five.id)
        assertFalse(five.dirty)
    }

    @Test fun takingOverSomethingNewAddsIt() {
        val s = newStore()
        val old = ClockStore.City(id = "dev_old12345.c", zone = "Asia/Tokyo", name = "Tokyo")
        assertNull(s.takeOver(old, old.id, "dev_new12345.u3", 2))
        assertEquals("dev_new12345.u3", s.cities().single().id)
    }

    @Test fun leavingSendsEverythingAgainNextTime() {
        val s = newStore()
        s.put(ClockStore.Alarm(id = "a", hour = 7, minute = 0))
        s.markSent("a", 2)
        s.delete("a")
        s.put(ClockStore.Alarm(id = "b", hour = 8, minute = 0))
        s.markSent("b", 3)
        s.forgetServer()
        assertNull(s.allRaw().firstOrNull { it.id == "a" })
        assertTrue(s.allRaw().all { it.dirty && it.rev == 0L })
    }

    @Test fun keptAfterRestartingTheApp() {
        val dir = Files.createTempDirectory("clock").toFile()
        val s = ClockStore.onFile(File(dir, "clock.json"))
        s.put(ClockStore.Alarm(id = "a", hour = 5, minute = 45, days = setOf(1, 3), label = "Run"))
        val again = ClockStore.onFile(File(dir, "clock.json"))
        assertEquals(s.alarm("a"), again.alarm("a"))
        assertEquals(4, again.presets().size)
    }

    @Test fun manyChangesTogetherAreSavedOnceAtTheEnd() {
        val s = newStore()
        var told = 0
        s.onChange { told++ }
        s.together {
            s.put(ClockStore.Alarm(id = "a", hour = 1, minute = 0))
            s.put(ClockStore.Alarm(id = "b", hour = 2, minute = 0))
            assertEquals(0, told)
        }
        assertEquals(1, told)
        assertEquals(2, s.alarms().size)
    }

    @Test fun onlySafeSoundsAreKept() {
        assertEquals("", ClockStore.safeSound("https://example.com/track.mp3"))
        assertEquals("", ClockStore.safeSound("file:///data/data/org.plentysoftware.clock/files/clock.json"))
        assertEquals("", ClockStore.safeSound("file:///system/media/../../data/x"))
        assertEquals("content://media/internal/audio/media/12", ClockStore.safeSound("content://media/internal/audio/media/12"))
        assertEquals("plentymusic:liked", ClockStore.safeSound("plentymusic:liked"))
        assertEquals("file:///system/media/audio/alarms/Cesium.ogg", ClockStore.safeSound("file:///system/media/audio/alarms/Cesium.ogg"))
    }

    @Test fun longNamesAreCut() {
        val o = JSONObject().put("kind", "alarm").put("label", "x".repeat(5000)).put("sound", "https://evil.example")
        val a = ClockStore.fromJson(o, "a") as ClockStore.Alarm
        assertEquals(ClockStore.MAX_LABEL, a.label.length)
        assertEquals("", a.sound)
    }

    @Test fun thousandsOfAlarmsAreFine() {
        val s = newStore()
        s.together { repeat(3000) { s.fromServer(ClockStore.Alarm(id = "a$it", hour = it % 24, minute = it % 60, label = "A$it"), "a$it", it.toLong() + 1, false) } }
        assertEquals(3000, s.alarms().size)
        assertEquals(3000, ClockStore.onFile(File(Files.createTempDirectory("clock").toFile(), "clock.json")).let { t ->
            t.importJson(s.toJson(includeMeta = false))
            t.alarms().size
        })
    }
}
