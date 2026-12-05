package org.plentysoftware.clock

import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import org.json.JSONArray
import org.json.JSONObject
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectClient
import java.net.HttpURLConnection
import java.net.URL
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Home Assistant, like the other Plenty apps: through your Plenty Connect server (it already holds Home Assistant's
 * address and token for the household), or, with no server, an address and a long-lived access token kept on this
 * phone (sealed with Android's key store, never in a settings file or sent anywhere else).
 *
 * What Clock does with it:
 * - Wake-up lights: chosen lights come on slowly (or scenes and scripts run) a few minutes before an alarm.
 * - Events: each alarm that rings, snoozes or stops is sent to Home Assistant as a "plenty_clock_alarm" event, for
 *   your own automations (blinds up, the coffee machine on, the heater off).
 */
object HomeAssistant {
    const val EVENT = "plenty_clock_alarm"
    /** What wake-up lights can be: things that turn on. */
    val DOMAINS = listOf("light", "scene", "script", "switch")

    data class Entity(val id: String, val name: String) {
        val domain get() = id.substringBefore('.')
    }

    class Problem(message: String) : Exception(message)

    fun mode(c: Context) = ClockPrefs(c).ha

    /** Set up enough to use: joined to a server (mode "server"), or an address and token here (mode "direct"). */
    fun ready(c: Context): Boolean = when (mode(c)) {
        "server" -> Connect.client(c).isJoined
        "direct" -> ClockPrefs(c).haUrl.isNotBlank() && Token.get(c) != null
        else -> false
    }

    fun lightsReady(c: Context) = ready(c) && ClockPrefs(c).haLights.isNotBlank()

    // ---------------------------------------------------------------- what can be turned on

    /** Lights, scenes, scripts and switches, by name. Over the network: not on the screen's thread. */
    fun entities(c: Context): List<Entity> {
        val out = ArrayList<Entity>()
        if (mode(c) == "server") {
            val r = server(c, "GET", "/api/v1/ha/entities?domains=" + DOMAINS.joinToString(","), null)
            r.jsonObject["entities"]?.jsonArray?.forEach { e ->
                val o = e.jsonObject
                val id = o["entity"]?.jsonPrimitive?.contentOrNull ?: return@forEach
                out.add(Entity(id, o["name"]?.jsonPrimitive?.contentOrNull ?: id))
            }
        } else {
            val arr = JSONArray(direct(c, "GET", "/api/states", null))
            for (i in 0 until arr.length()) {
                val o = arr.optJSONObject(i) ?: continue
                val id = o.optString("entity_id")
                if (id.substringBefore('.') !in DOMAINS) continue
                out.add(Entity(id, o.optJSONObject("attributes")?.optString("friendly_name")?.ifBlank { null } ?: id))
            }
        }
        return out.sortedWith(compareBy({ DOMAINS.indexOf(it.domain) }, { it.name.lowercase() }))
    }

    /** Checks the connection: null if it works, or what's wrong. */
    fun test(c: Context): String? = try {
        entities(c)
        null
    } catch (e: Exception) {
        e.message ?: e.javaClass.simpleName
    }

    // ---------------------------------------------------------------- doing things

    /** Wake-up lights for [a]: lights fade up over the minutes before it rings; scenes, scripts and switches turn on. */
    fun wakeLights(c: Context, a: ClockStore.Alarm) {
        if (!lightsReady(c) || !a.lights) return
        val prefs = ClockPrefs(c)
        val fade = prefs.haLead.coerceIn(1, 120) * 60
        prefs.haLights.split(',').map { it.trim() }.filter { it.contains('.') }.take(20).forEach { id ->
            val domain = id.substringBefore('.')
            if (domain !in DOMAINS) return@forEach
            val data = JSONObject().put("entity_id", id)
            if (domain == "light") data.put("brightness_pct", 100).put("transition", fade)
            try {
                service(c, domain, "turn_on", data)
            } catch (_: Exception) {
            }
        }
    }

    /** Tells Home Assistant an alarm [what] ("rang", "snoozed", "stopped"), if events are on. Away from the screen. */
    fun alarmEvent(c: Context, what: String, a: ClockStore.Alarm) {
        if (!ClockPrefs(c).haEvents || !ready(c)) return
        val app = c.applicationContext
        Thread {
            try {
                val data = JSONObject()
                    .put("event", what)
                    .put("alarm_id", a.id)
                    .put("label", a.label)
                    .put("time", "%02d:%02d".format(a.hour, a.minute))
                    .put("wake_up", a.type == ClockStore.WAKE)
                    .put("device", Build.MODEL)
                event(app, EVENT, data)
            } catch (_: Exception) {
            }
        }.start()
    }

    private fun service(c: Context, domain: String, service: String, data: JSONObject) {
        if (mode(c) == "server") {
            server(c, "POST", "/api/v1/ha/service", buildJsonObject {
                put("domain", domain)
                put("service", service)
                put("data", kotlinx.serialization.json.Json.parseToJsonElement(data.toString()))
            })
        } else direct(c, "POST", "/api/services/$domain/$service", data.toString())
    }

    private fun event(c: Context, type: String, data: JSONObject) {
        if (mode(c) == "server") {
            server(c, "POST", "/api/v1/ha/event", buildJsonObject {
                put("type", type)
                put("data", kotlinx.serialization.json.Json.parseToJsonElement(data.toString()))
            })
        } else direct(c, "POST", "/api/events/$type", data.toString())
    }

    // ---------------------------------------------------------------- the two ways in

    private fun server(c: Context, method: String, path: String, body: JsonObject?): kotlinx.serialization.json.JsonElement {
        val client = Connect.client(c)
        if (!client.isJoined) throw Problem(c.getString(R.string.clk_ha_no_server))
        try {
            return client.call(method, path, body)
        } catch (e: ConnectClient.ConnectException) {
            // an older server: it doesn't know these yet
            if (e.status == 404) throw Problem(c.getString(R.string.clk_ha_server_old))
            throw Problem(e.message ?: c.getString(R.string.clk_ha_failed))
        }
    }

    private fun direct(c: Context, method: String, path: String, body: String?): String {
        val base = ClockPrefs(c).haUrl.trim().trimEnd('/')
        val token = Token.get(c) ?: throw Problem(c.getString(R.string.clk_ha_no_token))
        if (!base.startsWith("http://") && !base.startsWith("https://")) throw Problem(c.getString(R.string.clk_ha_bad_address))
        val conn = (URL(base + path).openConnection() as HttpURLConnection).apply {
            requestMethod = method
            connectTimeout = 10_000
            readTimeout = 15_000
            instanceFollowRedirects = false
            setRequestProperty("Authorization", "Bearer $token")
            setRequestProperty("Content-Type", "application/json")
        }
        try {
            if (body != null) {
                conn.doOutput = true
                conn.outputStream.use { it.write(body.toByteArray()) }
            }
            val code = conn.responseCode
            if (code == 401) throw Problem(c.getString(R.string.clk_ha_token_refused))
            if (code !in 200..299) throw Problem(c.getString(R.string.clk_ha_answered, code))
            // at most 4 MB (a big house's list of everything)
            return conn.inputStream.use { input ->
                val out = java.io.ByteArrayOutputStream()
                val buf = ByteArray(16 * 1024)
                while (true) {
                    val n = input.read(buf)
                    if (n < 0) break
                    out.write(buf, 0, n)
                    if (out.size() > 4 * 1024 * 1024) throw Problem(c.getString(R.string.clk_ha_failed))
                }
                out.toString("UTF-8")
            }
        } catch (e: Problem) {
            throw e
        } catch (e: Exception) {
            throw Problem(c.getString(R.string.clk_ha_unreachable))
        } finally {
            conn.disconnect()
        }
    }

    /** The long-lived access token for "direct": sealed with a key only this app on this phone can use. */
    object Token {
        private const val ALIAS = "plenty_clock_ha"
        private fun prefs(c: Context) = c.applicationContext.getSharedPreferences("plenty_clock_ha", Context.MODE_PRIVATE)

        private fun key(): SecretKey {
            val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
            (ks.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
            val gen = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            gen.init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build())
            return gen.generateKey()
        }

        fun set(c: Context, token: String?) {
            if (token.isNullOrBlank()) {
                prefs(c).edit().remove("sealed").apply()
                return
            }
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, key())
            val sealed = cipher.iv + cipher.doFinal(token.trim().toByteArray())
            prefs(c).edit().putString("sealed", Base64.encodeToString(sealed, Base64.NO_WRAP)).apply()
        }

        fun get(c: Context): String? = try {
            val b = Base64.decode(prefs(c).getString("sealed", null) ?: return null, Base64.NO_WRAP)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, b, 0, 12))
            String(cipher.doFinal(b, 12, b.size - 12))
        } catch (_: Exception) {
            null
        }
    }
}
