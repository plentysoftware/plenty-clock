package org.plentysoftware.clock

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.plentysoftware.settings.PlentySettingsRules
import org.plentysoftware.settings.PlentySettingsRules.Value
import java.io.File

/** 0.20.1: every setting reaches a new phone, this phone's own stay here, and plain http only at home. */
class Clock0201Test {
    // ---------------------------------------------------------------- every setting, with its default

    @Test fun everySettingHasADefaultOfTheRightKind() {
        val d = ClockPrefs.DEFAULTS
        ClockPrefs.BOOLS.forEach { assertTrue(it, d[it] is Boolean) }
        ClockPrefs.INTS.forEach { (k, range) ->
            val v = d[k]
            assertTrue(k, v is Int)
            assertTrue("$k default in range", (v as Int) in range)
        }
        ClockPrefs.TEXTS.forEach { (k, ok) ->
            val v = d[k]
            assertTrue(k, v is String)
            assertTrue("$k default passes its own rule", ok(v as String))
        }
        assertEquals(-1L, d["holidays_calendar"])
        ClockPrefs.THIS_PHONE.forEach { assertTrue("$it has a default", it in d) }
        // nothing else: every default is one of Clock's settings
        val known = ClockPrefs.BOOLS + ClockPrefs.INTS.keys + ClockPrefs.TEXTS.keys + ClockPrefs.THIS_PHONE
        assertEquals(emptySet<String>(), d.keys - known)
        d.values.forEach { assertNotNull(PlentySettingsRules.kindOf(it)) }
    }

    @Test fun aNewPhoneTakesEverySettingButThisPhonesOwn() {
        PlentySettingsRules.appTextRules = ClockPrefs.TEXTS
        val incoming = mapOf(
            "snooze" to Value.Whole(15), "louder" to Value.Bool(false), "stop_by" to Value.Text("tap"),
            "readout_name" to Value.Text("Declan"), "ha_lights" to Value.Text("scene.wake_up"), "night_bright" to Value.Whole(20),
            "weather_lat" to Value.Text("-19.3"), "ha" to Value.Text("server"),
            // this phone's own: never taken
            "alarm_sound" to Value.Text(""), "ha_address" to Value.Text("http://192.168.1.5:8123"), "tab" to Value.Text("world"),
            "holidays_calendar" to Value.Whole(4),
            // not right: left out
            "flip" to Value.Text("dance"), "readout" to Value.Text("yes"),
        )
        val taken = PlentySettingsRules.accept(emptyMap(), incoming, defaults = ClockPrefs.DEFAULTS, phoneOnly = ClockPrefs.THIS_PHONE)
        assertEquals(
            mapOf(
                "snooze" to 15, "louder" to false, "stop_by" to "tap", "readout_name" to "Declan", "ha_lights" to "scene.wake_up",
                "night_bright" to 20, "weather_lat" to "-19.3", "ha" to "server",
            ),
            taken,
        )
    }

    @Test fun clocksSettingsArentTakenForSecretsOrPhoneState() {
        // a setting the shared rules would think secret or about this phone would never reach a new phone
        (ClockPrefs.DEFAULTS.keys - ClockPrefs.THIS_PHONE).forEach { k ->
            assertFalse("$k secret", PlentySettingsRules.isSecret(k))
            assertFalse("$k this phone", PlentySettingsRules.isThisPhoneOnly(k))
        }
    }

    // ---------------------------------------------------------------- plain http only on your own network

    @Test fun plainHttpIsAllowedForHomeButNotForClocksInternetServices() {
        val xml = File("src/main/res/xml/clk_network_security.xml").readText()
        assertTrue(Regex("<base-config[^>]*cleartextTrafficPermitted=\"true\"").containsMatchIn(xml))
        assertTrue(Regex("(?s)<domain-config cleartextTrafficPermitted=\"false\">.*open-meteo\\.com").containsMatchIn(xml))
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains("android:networkSecurityConfig=\"@xml/clk_network_security\""))
        // every request checks first: home addresses yes, the internet only over https
        assertTrue(org.plentysoftware.PlentyNet.safeToUse("http://192.168.1.20:8123"))
        assertTrue(org.plentysoftware.PlentyNet.safeToUse("http://10.0.2.2:8080"))
        assertFalse(org.plentysoftware.PlentyNet.safeToUse("http://api.open-meteo.com/v1/forecast"))
        assertFalse(org.plentysoftware.PlentyNet.safeToUse("http://8.8.8.8/"))
    }
}
