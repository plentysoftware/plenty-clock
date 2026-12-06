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
 * Through Plenty Connect (server 0.20.0, "ha-control" in its hello), Clock can only use the lights, scenes, scripts and
 * switches an admin has ticked on the server's Home Assistant page, and only if the admin lets you use Home Assistant.
 *
 * What Clock does with it:
 * - A scene when an alarm rings: each alarm can start one ticked scene (or light, script, switch), like "Wake up".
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

    /** What each kind of thing is called, for lists ("Scene", "Light"). */
    fun kindName(c: Context, domain: String) = c.getString(when (domain) {
        "scene" -> R.string.clk_ha_kind_scene
        "light" -> R.string.clk_ha_kind_light
        "script" -> R.string.clk_ha_kind_script
        else -> R.string.clk_ha_kind_switch
    })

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
    fun entities(c: Context, way: String = mode(c)): List<Entity> {
        val out = ArrayList<Entity>()
        if (way == "server") {
            if (!Connect.client(c).isJoined) throw Problem(c.getString(R.string.clk_ha_no_server))
            if (!serverHasIt(c)) throw Problem(c.getString(R.string.clk_ha_server_old))
            val r = server(c, "GET", "/api/v1/ha/entities?domains=" + DOMAINS.joinToString(","), null)
            r.jsonObject["entities"]?.jsonArray?.forEach { e ->
                val o = e.jsonObject
                val id = o["entity"]?.jsonPrimitive?.contentOrNull?.takeIf { it.isNotEmpty() && ClockStore.okEntity(it) } ?: return@forEach
                out.add(Entity(id, (o["name"]?.jsonPrimitive?.contentOrNull ?: id).take(ClockStore.MAX_LABEL)))
            }
        } else {
            val arr = JSONArray(direct(c, "GET", "/api/states", null))
            for (i in 0 until arr.length()) {
                val o = arr.optJSONObject(i) ?: continue
                val id = o.optString("entity_id")
                if (id.substringBefore('.') !in DOMAINS || !ClockStore.okEntity(id)) continue
                out.add(Entity(id, o.optJSONObject("attributes")?.optString("friendly_name")?.ifBlank { null } ?: id))
            }
        }
        return out.sortedWith(compareBy({ DOMAINS.indexOf(it.domain) }, { it.name.lowercase() }))
    }

    /**
     * Checks the connection: null if it works, or what's wrong. Through Plenty Connect it also says when nothing has
     * been ticked yet, as that's what an admin needs to do next.
     */
    fun test(c: Context): String? = try {
        // asked by hand: ask the server again too (it may have been updated since)
        Token.prefs(c).edit().remove("features_at").apply()
        val found = entities(c)
        if (found.isEmpty() && mode(c) == "server") c.getString(R.string.clk_ha_none_ticked) else null
    } catch (e: Exception) {
        e.message ?: e.javaClass.simpleName
    }

    /**
     * Whether this phone's Plenty Connect server has Home Assistant for apps (0.20.0 and later say "ha-control" in
     * their hello's features; older ones don't, and answer 404). Asked at most every few hours. Not on the screen's thread.
     */
    fun serverHasIt(c: Context): Boolean {
        val p = Token.prefs(c)
        val at = p.getLong("features_at", 0)
        if (System.currentTimeMillis() - at in 0 until 6 * 3600_000L) return p.getBoolean("ha_control", false)
        val has = try {
            val hello = Connect.client(c).hello()
            (hello["features"] as? kotlinx.serialization.json.JsonArray)?.any { it.jsonPrimitive.contentOrNull == "ha-control" } == true
        } catch (_: Exception) {
            // offline: what it said last time (or, never asked, try it and let a 404 say)
            return p.getBoolean("ha_control", at == 0L)
        }
        p.edit().putLong("features_at", System.currentTimeMillis()).putBoolean("ha_control", has).apply()
        return has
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

    /**
     * The alarm's own scene (or light, script, switch), started as it rings. Away from the screen; a problem is let go
     * (the alarm itself rings whatever happens).
     */
    fun alarmScene(c: Context, a: ClockStore.Alarm) {
        val id = a.scene.takeIf { it.isNotEmpty() && ClockStore.okEntity(it) } ?: return
        if (!ready(c)) return
        val app = c.applicationContext
        Thread {
            try {
                val domain = id.substringBefore('.')
                val data = JSONObject().put("entity_id", id)
                // a light: full brightness, quickly (wake-up lights fade in before the alarm instead)
                if (domain == "light") data.put("brightness_pct", 100).put("transition", 2)
                service(app, domain, "turn_on", data)
            } catch (_: Exception) {
            }
        }.start()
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
                    .put("label", a.label.take(ClockStore.MAX_LABEL))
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
            throw Problem(serverProblem(c, e.status, e.code) ?: e.message ?: c.getString(R.string.clk_ha_failed))
        } catch (e: Problem) {
            throw e
        } catch (e: Exception) {
            throw Problem(c.getString(R.string.clk_ha_server_unreachable))
        }
    }

    /** What the server's answer means, in plain words (null: its own message says it best). */
    fun serverProblem(c: Context, status: Int, code: String?): String? = when {
        // an older server: it doesn't know these yet
        status == 404 -> c.getString(R.string.clk_ha_server_old)
        code == "ha-off" -> c.getString(R.string.clk_ha_off)
        code == "ha-access" -> c.getString(R.string.clk_ha_no_access)
        code == "not-allowed" -> c.getString(R.string.clk_ha_not_allowed)
        status == 429 || code == "slow" -> c.getString(R.string.clk_ha_slow)
        else -> null
    }

    private fun direct(c: Context, method: String, path: String, body: String?): String {
        val base = ClockPrefs(c).haUrl.trim().trimEnd('/')
        val token = Token.get(c) ?: throw Problem(c.getString(R.string.clk_ha_no_token))
        if (!base.startsWith("http://") && !base.startsWith("https://")) throw Problem(c.getString(R.string.clk_ha_bad_address))
        // plain http only to your own network: the token would otherwise cross the internet unencrypted
        if (!org.plentysoftware.PlentyNet.safeToConnect(base + path)) throw Problem(c.getString(R.string.clk_ha_not_local))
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
        internal fun prefs(c: Context) = c.applicationContext.getSharedPreferences("plenty_clock_ha", Context.MODE_PRIVATE)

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
