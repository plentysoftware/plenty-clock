package org.plentysoftware.clock

import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectPull
import org.plentysoftware.share.PlentyDataSource
import org.plentysoftware.share.PlentyExport
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import org.fossify.commons.helpers.ensureBackgroundThread
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Your alarms, saved timers and world clocks on Plenty Connect: what changes here goes up, and what changed on
 * your other phones comes down (the last change wins; the server keeps the copy it replaced). They're yours
 * only: nobody else in the household sees them.
 */
object ClockSync {
    const val ALARMS = "alarms"
    private const val EVERY = 60 * 1000L
    private val running = AtomicBoolean(false)

    fun maybeSync(context: Context, force: Boolean = false, done: ((String?) -> Unit)? = null) {
        val app = context.applicationContext
        val client = Connect.client(app)
        if (!client.isJoined || (!force && System.currentTimeMillis() - Connect.lastSync(app) < EVERY) || !running.compareAndSet(false, true)) {
            done?.invoke(null)
            return
        }
        ensureBackgroundThread {
            val problem = try {
                if (Connect.sends(app, ALARMS)) syncOnce(app)
                Connect.setLastSync(app, System.currentTimeMillis())
                null
            } catch (e: Exception) {
                e.message ?: e.javaClass.simpleName
            } finally {
                running.set(false)
            }
            Connect.setLastProblem(app, problem)
            done?.invoke(problem)
        }
    }

    private fun syncOnce(context: Context) {
        val client = Connect.client(context)
        val store = ClockStore.get(context)
        // 1. what changed here
        store.allRaw().filter { it.dirty }.chunked(200).forEach { batch ->
            val body = buildJsonObject {
                put("lastWins", true)
                put("changes", JsonArray(batch.map { item ->
                    buildJsonObject {
                        put("c", ALARMS)
                        put("id", item.id)
                        put("base", item.rev)
                        put("share", "private")
                        put("deleted", item.deleted)
                        if (!item.deleted) put("data", Json.parseToJsonElement(ClockStore.data(item).toString()))
                    }
                }))
            }
            val results = client.call("POST", "/api/v1/sync", body).jsonObject["results"]?.jsonArray ?: JsonArray(emptyList())
            results.forEachIndexed { i, e ->
                val r = e.jsonObject
                val item = batch.getOrNull(i) ?: return@forEachIndexed
                if (r["ok"]?.jsonPrimitive?.booleanOrNull == true) store.markSent(item.id, r["rev"]?.jsonPrimitive?.longOrNull ?: item.rev)
            }
        }
        // 2. what changed on your other phones
        val me = client.personId
        ConnectPull(context, client, "clock").pull(listOf(ALARMS)) { changes ->
            changes.filter { me == null || it.owner == me }.forEach { ch ->
                val item = if (ch.deleted) null else ch.data?.let { ClockStore.fromJson(JSONObject(it.toString()), ch.id) }
                store.fromServer(item, ch.id, ch.rev, ch.deleted)
            }
        }
        Alarms.schedule(context)
    }

    /** After leaving the server. */
    fun forget(context: Context) {
        ClockStore.get(context).forgetServer()
        ConnectPull(context, Connect.client(context), "clock").reset()
    }
}

/** Move your data: alarms, saved timers and world clocks as one .json file. */
object ClockData : PlentyDataSource {
    override val appName = "Plenty Clock"
    override val kind = "alarms"

    override fun export(context: Context) = PlentyExport(
        "plenty-clock-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".json",
        "application/json",
        ClockStore.get(context).toJson(includeMeta = false).toString(2).toByteArray(),
    )

    override fun import(context: Context, bytes: ByteArray, name: String?): String {
        val o = try {
            JSONObject(bytes.toString(Charsets.UTF_8))
        } catch (_: Exception) {
            throw IllegalArgumentException(context.getString(R.string.clk_not_backup))
        }
        if (o.optJSONArray("items") == null) throw IllegalArgumentException(context.getString(R.string.clk_not_backup))
        val n = ClockStore.get(context).importJson(o)
        Alarms.schedule(context)
        ClockSync.maybeSync(context, force = true)
        return context.getString(R.string.clk_imported, n)
    }
}

class ClockApp : org.fossify.commons.FossifyApp() {
    override fun onCreate() {
        super.onCreate()
        org.plentysoftware.share.PlentyData.app = ClockData
        // the recycle bin puts deleted alarms, timers and cities back
        org.plentysoftware.bin.PlentyBin.restorers[ClockStore.BIN] = { c, e ->
            val item = ClockStore.fromJson(org.json.JSONObject(e.data))
            if (item != null) ClockStore.get(c).put(item.copyMeta(rev = 0))
            item != null
        }
        org.plentysoftware.connect.ConnectSync.register(this) { c, force, done -> ClockSync.maybeSync(c, force, done) }
        org.plentysoftware.connect.Connect.onLeft = { c -> ClockSync.forget(c) }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf(ClockSync.ALARMS to getString(R.string.clk_sync_kind))
        // anything changed (here, or from your other phones): set with Android again, and sent soon
        ClockStore.get(this).onChange {
            Alarms.schedule(this)
            org.plentysoftware.connect.ConnectSync.soon(this)
        }
        Alarms.schedule(this)
        Timers.reschedule(this)
    }
}
