package org.plentysoftware.clock

import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectPull
import org.plentysoftware.connect.ConnectRestore
import java.util.UUID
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
                val notKept = if (Connect.sends(app, ALARMS)) syncOnce(app) else emptyList()
                Connect.setLastSync(app, System.currentTimeMillis())
                notKeptWords(app, notKept)
            } catch (e: Exception) {
                e.message ?: e.javaClass.simpleName
            } finally {
                running.set(false)
            }
            Connect.setLastProblem(app, problem)
            done?.invoke(problem)
        }
    }

    /**
     * What to say when the server didn't keep some of what was sent ([problems], with its reasons), in plain words;
     * null when everything was kept. The things stay waiting on this phone and go again with the next sync.
     */
    fun notKeptWords(c: Context, problems: List<org.plentysoftware.connect.ConnectProblem>): String? {
        if (problems.isEmpty()) return null
        val why = problems.map { it.words }.distinct().take(2).joinToString(" ")
        return c.resources.getQuantityString(R.plurals.clk_sync_not_kept, problems.size, problems.size) + " " + why
    }

    /** Syncs once; returns what the server didn't keep, and why (each one stays waiting here). */
    private fun syncOnce(context: Context): List<org.plentysoftware.connect.ConnectProblem> {
        val notKept = ArrayList<org.plentysoftware.connect.ConnectProblem>()
        val client = Connect.client(context)
        val store = ClockStore.get(context)
        // 1. your things from an old install of this app or an old phone, taken over by this one (once each)
        store.together { ConnectRestore.run(context, client, ClockRestore(context)) }
        // 2. what changed on your other phones. First, so a new install's starting timers (and anything set again
        //    by hand) are matched with the same ones already on the server instead of being sent again as doubles.
        pull(context, client, store)
        //    then: newer settings from your other phones are used here; doubles (from older versions) made one;
        //    and this phone's settings go up if they changed
        ClockSettingsSync.afterPull(context)
        store.removeDoubles()
        ClockSettingsSync.beforePush(context)
        // 3. what changed here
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
            store.together { results.forEachIndexed { i, e ->
                val r = e.jsonObject
                val item = batch.getOrNull(i) ?: return@forEachIndexed
                if (r["ok"]?.jsonPrimitive?.booleanOrNull == true) store.markSent(item.id, r["rev"]?.jsonPrimitive?.longOrNull ?: item.rev, item)
                // not kept: the server's reason ("too-big", "full"...), to show on the Plenty Connect page
                else org.plentysoftware.connect.ConnectProblem.of(r, item.id, ALARMS, client.prefix ?: "")?.let { notKept.add(it) }
            } }
        }
        Alarms.schedule(context)
        return notKept
    }

    private fun pull(context: Context, client: org.plentysoftware.connect.ConnectClient, store: ClockStore) {
        val me = client.personId
        ConnectPull(context, client, "clock").pull(listOf(ALARMS)) { changes ->
            // yours only: alarms, timers and cities are never shared
            store.together { changes.filter { me == null || it.owner == me }.forEach { ch ->
                val item = if (ch.deleted) null else try {
                    ch.data?.let { ClockStore.fromJson(JSONObject(it.toString()), ch.id) }
                } catch (_: Exception) {
                    null
                }
                store.fromServer(item, ch.id, ch.rev, ch.deleted)
            } }
        }
    }

    /** After leaving the server. */
    fun forget(context: Context) {
        ClockStore.get(context).forgetServer()
        ConnectPull(context, Connect.client(context), "clock").reset()
    }
}

/**
 * Your alarms, timers and cities back from an old install or an old phone (Plenty Connect 0.11, [ConnectRestore]).
 * Clock's things keep the same id on the phone and on the server, so taking one over gives it this install's
 * name on both. Nothing is doubled: the copy already pulled, or the same thing made here, becomes the one taken over.
 */
class ClockRestore(context: Context) : ConnectRestore.App {
    private val app = context.applicationContext
    private val store = ClockStore.get(app)
    private val client = Connect.client(app)
    /** What each taken-over thing replaced here, to put back if the server says no. */
    private val replaced = HashMap<String, ClockStore.Item?>()

    override val collections = listOf(ClockSync.ALARMS)

    override fun isHere(change: ConnectPull.Change, localId: String) = store.has(change.id)

    override fun restore(change: ConnectPull.Change): String? {
        val pre = client.prefix ?: return null
        val item = change.data?.let { ClockStore.fromJson(JSONObject(it.toString()), change.id) } ?: return null
        // this install's own name, already here: nothing to make
        if (change.id.startsWith(pre)) {
            if (store.has(change.id)) return change.id.removePrefix(pre)
            store.takeOver(item, change.id, change.id, change.rev)
            return change.id.removePrefix(pre)
        }
        val local = UUID.randomUUID().toString()
        replaced[local] = store.takeOver(item, change.id, pre + local, change.rev)
        return local
    }

    override fun discard(change: ConnectPull.Change, localId: String) {
        val pre = client.prefix ?: return
        if (change.id.startsWith(pre)) return
        store.putBack(pre + localId, replaced.remove(localId))
    }
}

/**
 * Clock's settings on Plenty Connect, so your other phones and a new phone are set up the same (sounds and the
 * Home Assistant address stay on each phone; the token never leaves it). Each phone keeps one settings record;
 * the newest one from any of your phones is the one used.
 */
object ClockSettingsSync {
    private fun state(c: Context) = c.applicationContext.getSharedPreferences("plenty_clock_sync", Context.MODE_PRIVATE)

    /** The settings that go to your other phones. */
    fun snapshot(c: Context): JSONObject {
        val o = JSONObject()
        ClockPrefs(c).all().toSortedMap().forEach { (k, v) ->
            if (k in ClockPrefs.THIS_PHONE || org.plentysoftware.settings.PlentySettingsFile.isSecret(k)) return@forEach
            when (v) {
                is Boolean, is Int, is Long, is String -> o.put(k, v)
                is Float -> o.put(k, v.toDouble())
            }
        }
        return o
    }

    /**
     * Settings from a record (another phone, a backup): only settings Clock has, each as the kind of value it takes and
     * a value it can use ([ClockPrefs.accept]); never this phone's own or anything secret.
     */
    fun apply(c: Context, values: JSONObject) {
        val prefs = ClockPrefs(c)
        val e = prefs.raw().edit()
        values.keys().forEach { k ->
            if (k in ClockPrefs.THIS_PHONE || org.plentysoftware.settings.PlentySettingsFile.isSecret(k)) return@forEach
            when (val v = ClockPrefs.accept(k, values.opt(k))) {
                is Boolean -> e.putBoolean(k, v)
                is Int -> e.putInt(k, v)
                is String -> e.putString(k, v)
            }
        }
        e.apply()
    }

    private fun ownId(c: Context) = state(c).getString("own", null)

    /** Newer settings from another of your phones: used here. Older records from other phones are forgotten. */
    fun afterPull(c: Context) {
        val store = ClockStore.get(c)
        val own = ownId(c)
        val records = store.settingsRecords()
        val newest = records.maxByOrNull { it.changed } ?: return
        val st = state(c)
        if (newest.id != own && newest.changed > st.getLong("applied", 0)) {
            apply(c, newest.values)
            // what's here now is what was applied: not sent back as a change of this phone's
            st.edit().putLong("applied", newest.changed).putString("sent", snapshot(c).toString()).apply()
            Alarms.schedule(c)
        }
        records.filter { it.id != own && it.id != newest.id }.forEach { store.forgetLocally(it.id) }
    }

    /** This phone's settings changed since they were last sent (or seen): its record goes up. */
    fun beforePush(c: Context) {
        val now = snapshot(c).toString()
        val st = state(c)
        if (now == st.getString("sent", null)) return
        val store = ClockStore.get(c)
        val own = ownId(c)?.let { id -> store.settingsRecords().firstOrNull { it.id == id } }
        val changed = System.currentTimeMillis()
        val rec = (own ?: ClockStore.Settings()).copy(values = JSONObject(now), changed = changed)
        store.put(rec)
        st.edit().putString("own", rec.id).putString("sent", now).putLong("applied", changed).apply()
    }
}

/** Move your data: alarms, saved timers and world clocks as one .json file. */
object ClockData : PlentyDataSource {
    override val appName = "Plenty Clock"
    override val kind = "alarms"

    override fun export(context: Context) = PlentyExport(
        "plenty-clock-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".json",
        "application/json",
        ClockStore.get(context).toJson(includeMeta = false).put("settings", ClockSettingsSync.snapshot(context)).toString(2).toByteArray(),
    )

    override fun import(context: Context, bytes: ByteArray, name: String?): String {
        val o = try {
            JSONObject(bytes.toString(Charsets.UTF_8))
        } catch (_: Exception) {
            throw IllegalArgumentException(context.getString(R.string.clk_not_backup))
        }
        if (o.optJSONArray("items") == null) throw IllegalArgumentException(context.getString(R.string.clk_not_backup))
        val n = ClockStore.get(context).importJson(o)
        // Clock's own settings, if the file has them (files from before 0.20.0; newer ones carry them as a settings file too)
        o.optJSONObject("settings")?.let { ClockSettingsSync.apply(context, it) }
        Alarms.schedule(context)
        ClockSync.maybeSync(context, force = true)
        return context.getString(R.string.clk_imported, n)
    }

    /** An alarm or world clock someone shared with you (their Send once code, scanned here). */
    override fun importText(context: Context, text: String): String? {
        if (!ClockShare.isShared(text)) return null
        val n = ClockStore.get(context).importJson(JSONObject(text.trim()))
        Alarms.schedule(context)
        return if (n == 0) context.getString(R.string.clk_share_already_here) else context.getString(R.string.clk_imported, n)
    }
}

class ClockApp : org.fossify.commons.FossifyApp() {
    private var started = false

    /**
     * Before the phone is unlocked after a restart (an alarm ringing, or setting them again), only the ringing
     * parts run (see Locked): the shared start reads settings Android doesn't let an app read until the first
     * unlock. The whole start runs the moment the phone is unlocked, or when anything else opens.
     */
    @android.annotation.SuppressLint("MissingSuperCall") // called in start(), at once or once unlocked
    override fun onCreate() {
        if (!Locked.unlocked(this)) {
            Locked.whenUnlocked(this) { start() }
            return
        }
        start()
    }

    @Synchronized
    private fun start() {
        if (started) return
        started = true
        super.onCreate()
        org.plentysoftware.share.PlentyData.app = ClockData
        // scheduled backups (Settings › Backups): the same export as Your data's
        org.plentysoftware.share.PlentyBackups.schedule(this)
        // Clock keeps its settings on Plenty Connect its own way (its settings record in alarms)
        org.plentysoftware.connect.ConnectSettingsCopy.enabled = false
        // Clock's settings live in device storage (so alarms ring before the first unlock after a restart): settings
        // files, Move and Export everything carry them too (Locked.prefs is that file, moved there first if need be)
        // with every setting and its default, so a new phone gets each one (not only the ones it has set already)
        org.plentysoftware.settings.PlentySettingsFile.addFile(ClockPrefs.FILE, defaults = ClockPrefs.DEFAULTS) { Locked.prefs(it, ClockPrefs.FILE) }
        // sounds, the holidays calendar, the Home Assistant address and the open tab are this phone's own: never in a
        // settings file, Move your data or phone sync, and never taken from one
        org.plentysoftware.settings.PlentySettingsFile.phoneOnly(ClockPrefs.FILE, *ClockPrefs.THIS_PHONE.toTypedArray())
        org.plentysoftware.settings.PlentySettingsRules.appTextRules = ClockPrefs.TEXTS
        // the shared Permissions page, in Clock's words
        org.plentysoftware.settings.PlentyPermissions.why = mapOf(
            org.plentysoftware.settings.PlentyPermissions.NOTIFICATIONS to getString(R.string.clk_perm_notifications_info),
            org.plentysoftware.settings.PlentyPermissions.FULL_SCREEN to getString(R.string.clk_full_screen_info),
            org.plentysoftware.settings.PlentyPermissions.EXACT_ALARMS to getString(R.string.clk_exact_alarms_info),
            org.plentysoftware.settings.PlentyPermissions.BATTERY to getString(R.string.clk_battery_info),
            org.plentysoftware.settings.PlentyPermissions.CALENDAR to getString(R.string.clk_perm_calendar_info),
        )
        // widgets and the quick settings tile: under Make it yours
        org.plentysoftware.settings.SharedPages.makeItYoursExtras = { c ->
            listOf(org.plentysoftware.settings.SettingsSection(c.getString(R.string.clk_widgets_and_tiles), listOf(org.plentysoftware.settings.SettingsRow.Note(c.getString(R.string.clk_widgets_note)))))
        }
        // your other phone, and a folder (Settings › Plenty Connect › Other ways to sync)
        org.plentysoftware.sync.PlentySync.register(this, ClockPhoneSync)
        // the recycle bin puts deleted alarms, timers and cities back
        org.plentysoftware.bin.PlentyBin.restorers[ClockStore.BIN] = { c, e ->
            val item = ClockStore.fromJson(org.json.JSONObject(e.data))
            if (item != null) ClockStore.get(c).put(item.copyMeta(rev = 0))
            item != null
        }
        org.plentysoftware.connect.ConnectSync.register(this) { c, force, done -> ClockSync.maybeSync(c, force, done) }
        org.plentysoftware.connect.Connect.onLeft = { c -> ClockSync.forget(c) }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf(ClockSync.ALARMS to getString(R.string.clk_sync_kind))
        // doubled saved timers and cities from older versions, made one (also when not on a server)
        ClockStore.get(this).removeDoubles()
        // anything changed (here, or from your other phones): set with Android again, and sent soon
        ClockStore.get(this).onChange {
            Alarms.schedule(this)
            org.plentysoftware.connect.ConnectSync.soon(this)
            org.plentysoftware.sync.PlentySync.soon(this)
        }
        // a one-off alarm that rang while locked is off in the list too
        Locked.afterUnlock(this)
        Alarms.schedule(this)
        Timers.reschedule(this)
    }

    companion object {
        /** The whole start, if the app started while the phone was locked and it's unlocked now. */
        fun ensureStarted(c: Context) {
            if (Locked.unlocked(c)) (c.applicationContext as? ClockApp)?.start()
        }
    }
}
