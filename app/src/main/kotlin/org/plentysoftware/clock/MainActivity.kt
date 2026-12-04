package org.plentysoftware.clock

import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.text.Editable
import android.text.SpannableString
import android.text.Spanned
import android.text.TextWatcher
import android.text.format.DateFormat
import android.text.style.RelativeSizeSpan
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.widget.SwitchCompat
import androidx.core.view.ViewCompat
import com.google.android.material.floatingactionbutton.FloatingActionButton
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyBottomBar
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.showPlenty
import org.fossify.commons.activities.BaseSimpleActivity
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.PERMISSION_POST_NOTIFICATIONS
import java.time.Instant
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale

/** A big number on one line, shrinking to fit (see ClockBaseActivity.fit). */
fun fitText(tv: TextView, maxSp: Float) {
    tv.maxLines = 1
    tv.includeFontPadding = false
    androidx.core.widget.TextViewCompat.setAutoSizeTextTypeUniformWithConfiguration(tv, 14, maxSp.toInt(), 1, android.util.TypedValue.COMPLEX_UNIT_SP)
}

/** The height for a [fitText] number of [maxSp]. */
fun fitHeight(c: android.content.Context, maxSp: Float) =
    android.util.TypedValue.applyDimension(android.util.TypedValue.COMPLEX_UNIT_SP, maxSp * 1.25f, c.resources.displayMetrics).toInt()

abstract class ClockBaseActivity : BaseSimpleActivity() {
    companion object {
        /** The widest the cards get. */
        const val MAX_CONTENT_DP = 640
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        // the app's whole start, if it started while the phone was locked after a restart (an alarm rang)
        ClockApp.ensureStarted(this)
        super.onCreate(savedInstanceState)
    }

    override fun onResume() {
        super.onResume()
        // the colours for the ringing screen before an unlock after a restart
        Locked.saveLook(this, Locked.Look(PlentyTheme.shownBarColor(this), PlentyTheme.buttonColor(this), PlentyTheme.corner(this, 36) / resources.displayMetrics.density))
    }

    override fun getAppIconIDs() = arrayListOf(R.mipmap.ic_launcher)
    override fun getAppLauncherName() = getString(R.string.app_launcher_name)
    override fun getRepositoryName() = null

    /** "5:30" with a small "am", or "17:30" on a 24-hour phone. */
    fun timeText(hour: Int, minute: Int, small: Float = 0.45f): CharSequence {
        if (DateFormat.is24HourFormat(this)) return "%d:%02d".format(hour, minute)
        val h = if (hour % 12 == 0) 12 else hour % 12
        val ap = if (hour < 12) getString(R.string.clk_am) else getString(R.string.clk_pm)
        val s = SpannableString("%d:%02d %s".format(h, minute, ap))
        s.setSpan(RelativeSizeSpan(small), s.length - ap.length, s.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        return s
    }

    /**
     * A big number (a time, a countdown) that always fits on one line: as big as [maxSp], smaller on a small
     * screen, with large text, or a long time like 12:45:30. Its height is [fitHeight].
     */
    fun fit(tv: TextView, maxSp: Float) = fitText(tv, maxSp)

    /** 16 dp at the sides, more on a wide screen (a tablet, sideways), so the cards aren't stretched across it. */
    fun sidePadding(): Int {
        val w = resources.configuration.screenWidthDp
        return PlentyUi.dp(this, maxOf(16, (w - MAX_CONTENT_DP) / 2))
    }

    /** The height for a [fit] number of [maxSp]. */
    fun fitHeight(maxSp: Float) = fitHeight(this, maxSp)

    fun timeText(at: Long, zone: ZoneId = ZoneId.systemDefault(), small: Float = 0.45f): CharSequence {
        val t = Instant.ofEpochMilli(at).atZone(zone)
        return timeText(t.hour, t.minute, small)
    }
}

/**
 * Plenty Clock's main screen: Alarms, World, Timer and Stopwatch along the bottom, in the coloured bar; the title
 * and the next alarm at the top, with Settings.
 */
class MainActivity : ClockBaseActivity() {
    private val store by lazy { ClockStore.get(this) }
    private val prefs by lazy { ClockPrefs(this) }
    private lateinit var top: PlentyTopBar
    private lateinit var bottom: PlentyBottomBar
    private lateinit var content: FrameLayout
    private lateinit var fab: FloatingActionButton
    private var tab = ALARMS
    private val handler = Handler(Looper.getMainLooper())
    private val changed = { runOnUiThread { draw() } }
    private var ticker: (() -> Unit)? = null

    /** The new-timer digits as typed (up to six: hhmmss). */
    private var typed = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        tab = savedInstanceState?.getString("tab") ?: intent.getStringExtra(EXTRA_TAB) ?: prefs.tab
        typed = savedInstanceState?.getString("typed") ?: ""
        val root = FrameLayout(this)
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, getString(R.string.clk_settings)) {
            startActivity(Intent(this, ClockSettingsActivity::class.java))
        }
        column.addView(top)
        content = FrameLayout(this)
        column.addView(content, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        bottom = PlentyBottomBar(this)
        bottom.setTabs(listOf(
            PlentyBottomBar.Tab(ALARMS, R.drawable.clk_ic_alarm, getString(R.string.clk_alarms)),
            PlentyBottomBar.Tab(WORLD, R.drawable.clk_ic_world, getString(R.string.clk_world)),
            PlentyBottomBar.Tab(TIMER, R.drawable.clk_ic_timer, getString(R.string.clk_timer)),
            PlentyBottomBar.Tab(STOPWATCH, R.drawable.clk_ic_stopwatch, getString(R.string.clk_stopwatch)),
        ), tab)
        bottom.onSelect = { open(it) }
        column.addView(bottom)
        root.addView(column)
        fab = FloatingActionButton(this).apply {
            setImageResource(R.drawable.clk_ic_add)
            setOnClickListener { add() }
        }
        root.addView(fab, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM or Gravity.END))
        PlentyUi.placeFab(fab, bottom)
        setContentView(root)
        store.onChange(changed)
        Timers.onChange(changed)
        org.plentysoftware.welcome.PlentyWelcome.maybeShow(this)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("tab", tab)
        outState.putString("typed", typed)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra(EXTRA_TAB)?.let { open(it); bottom.select(it) }
    }

    override fun onDestroy() {
        store.removeListener(changed)
        Timers.removeListener(changed)
        handler.removeCallbacksAndMessages(null)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        bottom.colour()
        val bar = PlentyTheme.shownBarColor(this)
        window.setStatusBarAppearance(bar)
        window.setNavigationBarAppearance(bar)
        content.setBackgroundColor(getProperBackgroundColor())
        fab.backgroundTintList = ColorStateList.valueOf(PlentyTheme.buttonColor(this))
        fab.imageTintList = ColorStateList.valueOf(PlentyTheme.onColor(PlentyTheme.buttonColor(this)))
        draw()
        tick()
        lookUpEvent(force = true)
        Alarms.schedule(this)
        ClockSync.maybeSync(this)
        org.plentysoftware.connect.ConnectSync.schedule(this)
    }

    override fun onPause() {
        super.onPause()
        prefs.tab = tab
        handler.removeCallbacksAndMessages(null)
    }

    private fun open(id: String) {
        tab = id
        draw()
        tick()
    }

    private fun tick() {
        handler.removeCallbacksAndMessages(null)
        val every = if (tab == STOPWATCH && Stopwatch.running(this)) 40L else 1000L
        handler.postDelayed(object : Runnable {
            override fun run() {
                ticker?.invoke()
                handler.postDelayed(this, if (tab == STOPWATCH && Stopwatch.running(this@MainActivity)) 40L else 1000L)
            }
        }, every)
    }

    // ---------------------------------------------------------------- colours and bits

    private val page get() = getProperBackgroundColor()
    private val ink get() = getProperTextColor()
    private val muted get() = PlentyTheme.mix(ink, page, 0.4f)
    private val card get() = PlentyUi.cardColor(this)
    private val accent get() = PlentyTheme.buttonColor(this)
    private val textAccent get() = PlentyTheme.textAccent(this)
    private val soft get() = PlentyTheme.mix(card, accent, if (PlentyTheme.isDark(this)) 0.28f else 0.2f)
    private fun dp(v: Int) = PlentyUi.dp(this, v)

    private fun ripple(color: Int, radius: Int) = RippleDrawable(
        ColorStateList.valueOf(PlentyTheme.mix(color, if (PlentyTheme.luminance(color) > 0.5) 0xFF000000.toInt() else 0xFFFFFFFF.toInt(), 0.16f)),
        PlentyUi.rounded(this, color, radius, stroke = if (PlentyTheme.isSimple(this) || PlentyTheme.highContrast(this)) muted else 0), null,
    )

    private fun cardBox(): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = ripple(card, 24)
        setPadding(dp(18), dp(16), dp(18), dp(16))
    }

    private fun pillButton(label: String, filled: Boolean = false, onClick: () -> Unit) = TextView(this).apply {
        text = label
        gravity = Gravity.CENTER
        textSize = 15f
        setTypeface(typeface, Typeface.BOLD)
        val bg = if (filled) accent else soft
        setTextColor(if (filled) PlentyTheme.onColor(bg) else PlentyTheme.readableAccent(accent, bg, true))
        background = ripple(bg, 26)
        minHeight = dp(48)
        setPadding(dp(18), 0, dp(18), 0)
        isClickable = true
        setOnClickListener { onClick() }
    }

    private fun roundButton(icon: Int, description: String, filled: Boolean, size: Int = 64, onClick: () -> Unit) = ImageView(this).apply {
        setImageResource(icon)
        val bg = if (filled) accent else soft
        imageTintList = ColorStateList.valueOf(if (filled) PlentyTheme.onColor(bg) else PlentyTheme.readableAccent(accent, bg, true))
        scaleType = ImageView.ScaleType.CENTER
        background = ripple(bg, size / 2)
        contentDescription = description
        layoutParams = LinearLayout.LayoutParams(dp(size), dp(size))
        isClickable = true
        setOnClickListener { onClick() }
    }

    private fun scroller(inner: View): ScrollView = ScrollView(this).apply {
        isFillViewport = true
        clipToPadding = false
        addView(inner)
    }

    private fun column(): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        val side = sidePadding()
        setPadding(side, dp(14), side, dp(110))
    }

    private fun gap(v: LinearLayout, h: Int) = v.addView(View(this), LinearLayout.LayoutParams(1, dp(h)))

    // ---------------------------------------------------------------- drawing

    private fun draw() {
        content.removeAllViews()
        ticker = null
        fab.visibility = if (tab == ALARMS || tab == WORLD) View.VISIBLE else View.GONE
        fab.contentDescription = getString(if (tab == ALARMS) R.string.clk_add_alarm else R.string.clk_add_city)
        when (tab) {
            ALARMS -> drawAlarms()
            WORLD -> drawWorld()
            TIMER -> drawTimers()
            else -> drawStopwatch()
        }
        // the first delete says where it went (the recycle bin)
        org.plentysoftware.bin.PlentyBin.tellIfPending(this)
    }

    private fun add() {
        when (tab) {
            ALARMS -> startActivity(Intent(this, AlarmEditActivity::class.java))
            WORLD -> addCity()
        }
    }

    // ---- Alarms

    private fun drawAlarms() {
        top.setTitle(getString(R.string.clk_alarms))
        val next = Alarms.next(this)
        top.setSubtitle(next?.let { (_, at) -> getString(R.string.clk_next_alarm, Alarms.untilText(this, at), dayAndTime(at)) } ?: getString(R.string.clk_no_alarms_on))
        ticker = {
            Alarms.next(this)?.let { (_, at) -> top.setSubtitle(getString(R.string.clk_next_alarm, Alarms.untilText(this, at), dayAndTime(at))) }
            // the event started (the next one now), or every five minutes
            lookUpEvent()
        }
        val col = column()
        val alarms = store.alarms()
        if (alarms.isEmpty()) {
            col.addView(empty(R.drawable.clk_ic_alarm, getString(R.string.clk_no_alarms), getString(R.string.clk_no_alarms_hint)))
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED && alarms.isNotEmpty()) {
            col.addView(notice(getString(R.string.clk_needs_notifications)) { handlePermission(PERMISSION_POST_NOTIFICATIONS) { draw() } })
            gap(col, 10)
        }
        if (Build.VERSION.SDK_INT >= 34 && !(getSystemService(android.app.NotificationManager::class.java).canUseFullScreenIntent()) && alarms.isNotEmpty()) {
            col.addView(notice(getString(R.string.clk_needs_full_screen)) {
                try {
                    startActivity(Intent(Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT, android.net.Uri.parse("package:$packageName")))
                } catch (_: Exception) {
                }
            })
            gap(col, 10)
        }
        nextEvent?.let { e ->
            col.addView(eventCard(e))
            gap(col, 10)
        }
        alarms.forEach { a ->
            col.addView(alarmCard(a))
            gap(col, 10)
        }
        content.addView(scroller(col))
    }

    // ---------------------------------------------------------------- the next calendar event (Settings, Alarms)

    /** The next calendar event, looked up when Clock opens and every few minutes while it's open. */
    private var nextEvent: NextEvent.Event? = null
    private var eventLooked = 0L
    @Volatile private var eventLooking = false

    private fun lookUpEvent(force: Boolean = false) {
        if (!NextEvent.shown(this)) {
            if (nextEvent != null) {
                nextEvent = null
                if (tab == ALARMS) draw()
            }
            return
        }
        val now = System.currentTimeMillis()
        if (eventLooking || (!force && now - eventLooked < 5 * 60_000L && nextEvent?.let { it.begin > now || it.allDay } != false)) return
        eventLooking = true
        eventLooked = now
        org.fossify.commons.helpers.ensureBackgroundThread {
            val found = NextEvent.find(applicationContext)
            runOnUiThread {
                eventLooking = false
                if (isDestroyed) return@runOnUiThread
                if (found != nextEvent) {
                    nextEvent = found
                    if (tab == ALARMS) draw()
                }
            }
        }
    }

    private fun eventCard(e: NextEvent.Event): View = cardBox().apply {
        contentDescription = getString(R.string.clk_next_in_calendar) + ": " + e.title.ifBlank { getString(R.string.clk_no_title) } + ", " + NextEvent.whenText(this@MainActivity, e)
        addView(PlentyUi.text(this@MainActivity, getString(R.string.clk_next_in_calendar), 0.85f, PlentyTheme.readableAccent(accent, card, true), bold = true))
        addView(PlentyUi.text(this@MainActivity, e.title.ifBlank { getString(R.string.clk_no_title) }, 1.1f, ink, bold = true).apply {
            maxLines = 2
            ellipsize = android.text.TextUtils.TruncateAt.END
        })
        addView(PlentyUi.text(this@MainActivity, NextEvent.whenText(this@MainActivity, e), 0.95f, muted))
        isClickable = true
        setOnClickListener { NextEvent.open(this@MainActivity, e) }
    }

    private fun dayAndTime(at: Long): String {
        val t = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault())
        val day = t.dayOfWeek.getDisplayName(java.time.format.TextStyle.SHORT, Locale.getDefault())
        return "$day " + timeText(t.hour, t.minute, 1f).toString()
    }

    private fun alarmCard(a: ClockStore.Alarm): View {
        val box = cardBox()
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val left = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        if (a.label.isNotBlank()) left.addView(PlentyUi.text(this, a.label, 0.9f, muted))
        left.addView(TextView(this).apply {
            text = timeText(a.hour, a.minute)
            setTextColor(if (a.on) ink else muted)
            fit(this, 40f)
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(40f)))
        row.addView(left, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        val sw = SwitchCompat(this).apply {
            isChecked = a.on
            thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(accent, PlentyTheme.mix(card, ink, 0.15f)))
            trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(PlentyTheme.mix(accent, card, 0.5f), PlentyTheme.mix(card, ink, 0.35f)))
            contentDescription = getString(R.string.clk_alarm_on_for, a.label.ifBlank { timeText(a.hour, a.minute, 1f).toString() })
            setOnCheckedChangeListener { _, on ->
                // turning a one-off alarm on: it rings at the next time from now
                store.put(a.copy(on = on, setAt = if (on && a.days.isEmpty()) System.currentTimeMillis() else a.setAt, skipUntil = 0))
                if (on) Alarms.nextAt(a.copy(on = true, setAt = System.currentTimeMillis()), System.currentTimeMillis())?.let {
                    this@MainActivity.toast(getString(R.string.clk_rings_in, Alarms.untilText(this@MainActivity, it)))
                } else Snooze.cancel(this@MainActivity, a.id)
            }
        }
        row.addView(sw)
        box.addView(row)
        // the days, or when it rings once
        val days = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        if (a.days.isEmpty()) {
            days.addView(PlentyUi.text(this, Alarms.daysText(this, a), 0.85f, muted))
        } else {
            for (d in 1..7) {
                val inIt = d in a.days
                days.addView(TextView(this).apply {
                    text = java.time.DayOfWeek.of(d).getDisplayName(java.time.format.TextStyle.NARROW, Locale.getDefault())
                    textSize = 12f
                    gravity = Gravity.CENTER
                    setTypeface(typeface, Typeface.BOLD)
                    setTextColor(if (inIt) PlentyTheme.readableAccent(accent, soft, true) else muted)
                    if (inIt) background = PlentyUi.rounded(this@MainActivity, soft, 12)
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                    // a little bigger with large text, so the letters don't run into each other
                    minWidth = dp(24)
                    minHeight = dp(24)
                    setPadding(dp(3), 0, dp(3), 0)
                }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(4) })
            }
            days.contentDescription = Alarms.daysText(this, a)
        }
        box.addView(days, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        val snoozed = Snooze.until(this, a.id)
        val extra = when {
            snoozed > 0 -> getString(R.string.clk_snoozed_until, timeText(snoozed, small = 1f))
            a.on && a.skipUntil > System.currentTimeMillis() -> getString(R.string.clk_skipping_next)
            else -> null
        }
        extra?.let { box.addView(PlentyUi.text(this, it, 0.85f, textAccent).apply { setPadding(0, dp(8), 0, 0) }) }
        box.isClickable = true
        box.setOnClickListener { startActivity(Intent(this, AlarmEditActivity::class.java).putExtra(Alarms.EXTRA_ID, a.id)) }
        box.setOnLongClickListener { alarmMenu(a); true }
        ViewCompat.setAccessibilityDelegate(box, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.addAction(androidx.core.view.accessibility.AccessibilityNodeInfoCompat.AccessibilityActionCompat(android.view.accessibility.AccessibilityNodeInfo.ACTION_LONG_CLICK, getString(R.string.clk_more)))
            }
        })
        return box
    }

    private fun alarmMenu(a: ClockStore.Alarm) {
        val skipping = a.skipUntil > System.currentTimeMillis()
        val snoozed = Snooze.until(this, a.id) > 0
        val options = ArrayList<Pair<String, () -> Unit>>()
        if (snoozed) options.add(getString(R.string.clk_cancel_snooze) to { Snooze.cancel(this, a.id); draw() })
        if (a.on && a.days.isNotEmpty() && !skipping) options.add(getString(R.string.clk_skip_next) to {
            Alarms.nextAt(a, System.currentTimeMillis())?.let { store.put(a.copy(skipUntil = it)) }
            Unit
        })
        if (skipping) options.add(getString(R.string.clk_dont_skip) to { store.put(a.copy(skipUntil = 0)) })
        options.add(getString(R.string.clk_duplicate) to { store.put(a.copy(id = java.util.UUID.randomUUID().toString(), rev = 0)) })
        options.add(getString(R.string.clk_delete) to {
            Snooze.cancel(this, a.id)
            store.delete(a.id)
        })
        AlertDialog.Builder(this).setTitle(a.label.ifBlank { timeText(a.hour, a.minute, 1f).toString() })
            .setItems(options.map { it.first }.toTypedArray()) { _, i -> options[i].second() }
            .showPlenty(this)
    }

    private fun notice(words: String, onClick: () -> Unit) = cardBox().apply {
        background = ripple(soft, 20)
        addView(PlentyUi.text(this@MainActivity, words, 0.9f, PlentyTheme.readableAccent(ink, soft, true)))
        isClickable = true
        setOnClickListener { onClick() }
    }

    private fun empty(icon: Int, title: String, hint: String) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        setPadding(dp(24), dp(64), dp(24), dp(24))
        addView(ImageView(this@MainActivity).apply {
            setImageResource(icon)
            imageTintList = ColorStateList.valueOf(textAccent)
            background = PlentyUi.rounded(this@MainActivity, soft, 24)
            scaleType = ImageView.ScaleType.CENTER
        }, LinearLayout.LayoutParams(dp(72), dp(72)))
        addView(PlentyUi.text(this@MainActivity, title, 1.2f, bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(16), 0, dp(6)) })
        addView(PlentyUi.text(this@MainActivity, hint, 0.9f, muted).apply { gravity = Gravity.CENTER })
    }

    // ---- World

    private fun drawWorld() {
        top.setTitle(getString(R.string.clk_world))
        top.setSubtitle(null)
        val col = column()
        val here = ZoneId.systemDefault()
        val head = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = PlentyUi.rounded(this@MainActivity, card, 28)
            setPadding(dp(18), dp(18), dp(18), dp(18))
        }
        val face = AnalogClockView(this, PlentyTheme.mix(card, page, 0.6f), ink, PlentyTheme.mix(ink, card, 0.6f), accent)
        face.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        val faceSize = if (resources.configuration.screenWidthDp < 380) 96 else 124
        head.addView(face, LinearLayout.LayoutParams(dp(faceSize), dp(faceSize)))
        val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), 0, 0, 0) }
        val big = TextView(this).apply { setTextColor(ink); typeface = Typeface.create("sans-serif-light", Typeface.NORMAL); fit(this, 44f) }
        val date = PlentyUi.text(this, "", 0.95f, muted)
        words.addView(big, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(44f)))
        words.addView(date)
        if (prefs.homeCity) words.addView(PlentyUi.text(this, Zones.cityName(here.id), 0.85f, textAccent, bold = true))
        head.addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        col.addView(head)
        gap(col, 14)
        val times = ArrayList<Pair<TextView, String>>()
        val cities = store.cities()
        if (cities.isEmpty()) {
            col.addView(PlentyUi.text(this, getString(R.string.clk_no_cities), 0.9f, muted).apply { gravity = Gravity.CENTER; setPadding(dp(16), dp(24), dp(16), dp(24)) })
        }
        cities.forEach { c ->
            val box = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                background = ripple(card, 22)
                setPadding(dp(18), dp(14), dp(18), dp(14))
                isClickable = true
                setOnLongClickListener { cityMenu(c); true }
                setOnClickListener { cityMenu(c) }
            }
            val left = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            left.addView(PlentyUi.text(this, c.name, 1.05f, bold = true).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
            left.addView(PlentyUi.text(this, Zones.dayText(this, c.zone) + " · " + Zones.offsetText(this, c.zone), 0.82f, muted))
            box.addView(left, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            val t = TextView(this).apply { textSize = 30f; setTextColor(ink); typeface = Typeface.create("sans-serif-light", Typeface.NORMAL) }
            box.addView(t)
            times.add(t to c.zone)
            col.addView(box)
            gap(col, 10)
        }
        val update = {
            val now = System.currentTimeMillis()
            big.text = timeText(now)
            date.text = ZonedDateTime.now().format(DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL))
            times.forEach { (v, z) -> v.text = timeText(now, ZoneId.of(z)) }
            face.invalidate()
        }
        update()
        ticker = update
        content.addView(scroller(col))
    }

    private fun cityMenu(c: ClockStore.City) {
        val list = store.cities()
        val i = list.indexOfFirst { it.id == c.id }
        val options = ArrayList<Pair<String, () -> Unit>>()
        if (i > 0) options.add(getString(R.string.clk_move_up) to { reorder(list, i, i - 1) })
        if (i < list.size - 1) options.add(getString(R.string.clk_move_down) to { reorder(list, i, i + 1) })
        options.add(getString(R.string.clk_remove) to { store.delete(c.id) })
        AlertDialog.Builder(this).setTitle(c.name).setItems(options.map { it.first }.toTypedArray()) { _, k -> options[k].second() }.showPlenty(this)
    }

    private fun reorder(list: List<ClockStore.City>, from: Int, to: Int) {
        val m = list.toMutableList()
        val c = m.removeAt(from)
        m.add(to, c)
        m.forEachIndexed { n, city -> if (city.order != n) store.put(city.copy(order = n)) }
    }

    private fun addCity() {
        val all = Zones.all()
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), 0) }
        val field = EditText(this).apply {
            hint = getString(R.string.clk_search_cities)
            setSingleLine()
            setTextColor(ink)
            setHintTextColor(muted)
        }
        box.addView(field)
        val listBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        box.addView(ScrollView(this).apply { addView(listBox) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(340)))
        var dialog: AlertDialog? = null
        fun fill(q: String) {
            listBox.removeAllViews()
            all.filter { q.isBlank() || it.second.contains(q, true) || it.first.contains(q, true) }.take(80).forEach { (zone, name) ->
                listBox.addView(TextView(this).apply {
                    this.text = name
                    textSize = 16f
                    setTextColor(this@MainActivity.ink)
                    minHeight = dp(48)
                    gravity = Gravity.CENTER_VERTICAL
                    setPadding(dp(4), 0, dp(4), 0)
                    isClickable = true
                    setOnClickListener {
                        store.put(ClockStore.City(zone = zone, name = name, order = store.cities().size))
                        dialog?.dismiss()
                    }
                    contentDescription = "$name, ${Zones.offsetText(this@MainActivity, zone)}"
                })
            }
        }
        fill("")
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun afterTextChanged(s: Editable?) = fill(s?.toString().orEmpty())
        })
        dialog = AlertDialog.Builder(this).setTitle(getString(R.string.clk_add_city)).setView(box).setNegativeButton(android.R.string.cancel, null).showPlenty(this)
    }

    // ---- Timer

    private fun drawTimers() {
        top.setTitle(getString(R.string.clk_timer))
        val running = Timers.all(this)
        top.setSubtitle(if (running.any { it.running }) getString(R.string.clk_timers_running, running.count { it.running }) else null)
        val col = column()
        val updates = ArrayList<() -> Unit>()
        running.forEach { t ->
            val box = cardBox().apply { gravity = Gravity.CENTER_HORIZONTAL }
            box.addView(PlentyUi.text(this, t.label.ifBlank { getString(R.string.clk_timer) }, 0.95f, muted, bold = true).apply { gravity = Gravity.CENTER; maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
            val ringBox = FrameLayout(this)
            val ring = RingView(this, soft, accent, dp(11).toFloat())
            ringBox.addView(ring, FrameLayout.LayoutParams(dp(220), dp(220), Gravity.CENTER))
            val inner = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER }
            val left = TextView(this).apply { setTextColor(ink); typeface = Typeface.create("sans-serif-light", Typeface.NORMAL); gravity = Gravity.CENTER; fit(this, 46f) }
            val sub = PlentyUi.text(this, "", 0.8f, muted).apply { gravity = Gravity.CENTER; maxLines = 2 }
            inner.addView(left, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(46f)))
            inner.addView(sub)
            ringBox.addView(inner, FrameLayout.LayoutParams(dp(170), ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
            box.addView(ringBox, LinearLayout.LayoutParams(dp(220), dp(220)).apply { topMargin = dp(12); bottomMargin = dp(14) })
            val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
            buttons.addView(pillButton(getString(R.string.clk_add_minute)) { Timers.addMinute(this, t.id) })
            buttons.addView(roundButton(if (t.running) R.drawable.clk_ic_pause else R.drawable.clk_ic_play, getString(if (t.running) R.string.clk_pause else R.string.clk_start), true, 68) {
                if (t.running) Timers.pause(this, t.id) else if (Timers.leftNow(t) > 0) Timers.resume(this, t.id) else { Timers.reset(this, t.id); Timers.resume(this, t.id) }
            }, LinearLayout.LayoutParams(dp(68), dp(68)).apply { marginStart = dp(16); marginEnd = dp(16) })
            buttons.addView(pillButton(getString(if (t.running) R.string.clk_reset else R.string.clk_remove)) {
                if (t.running) Timers.reset(this, t.id) else Timers.remove(this, t.id)
            })
            box.addView(buttons)
            val update = {
                val ms = Timers.leftNow(t)
                left.text = hms(ms)
                ring.fraction = if (t.total > 0) ms.toFloat() / t.total else 0f
                sub.text = if (t.running) getString(R.string.clk_ends_at, timeText(t.endsAt, small = 1f)) else getString(R.string.clk_paused)
                left.contentDescription = getString(R.string.clk_time_left, hms(ms))
            }
            update()
            updates.add(update)
            col.addView(box)
            gap(col, 12)
        }
        // a new timer: type the time
        val entry = cardBox().apply { gravity = Gravity.CENTER_HORIZONTAL }
        entry.addView(PlentyUi.text(this, getString(if (running.isEmpty()) R.string.clk_set_timer else R.string.clk_another_timer), 0.95f, muted, bold = true))
        val shown = TextView(this).apply { gravity = Gravity.CENTER; typeface = Typeface.create("sans-serif-light", Typeface.NORMAL); fit(this, 44f) }
        fun showTyped() {
            val d = typed.padStart(6, '0')
            shown.text = "${d.substring(0, 2)}h ${d.substring(2, 4)}m ${d.substring(4)}s"
            shown.setTextColor(if (typed.isEmpty()) muted else ink)
        }
        showTyped()
        entry.addView(shown, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(44f)).apply { topMargin = dp(6); bottomMargin = dp(10) })
        val pad = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        listOf(listOf("1", "2", "3"), listOf("4", "5", "6"), listOf("7", "8", "9"), listOf("00", "0", "⌫")).forEach { r ->
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            r.forEachIndexed { i, k ->
                val key = TextView(this).apply {
                    text = k
                    textSize = 22f
                    gravity = Gravity.CENTER
                    setTextColor(ink)
                    background = ripple(PlentyTheme.mix(card, page, 0.6f), 20)
                    isClickable = true
                    contentDescription = if (k == "⌫") getString(R.string.clk_delete_digit) else k
                    setOnClickListener {
                        typed = when (k) {
                            "⌫" -> typed.dropLast(1)
                            else -> (typed + k).trimStart('0').take(6)
                        }
                        showTyped()
                    }
                }
                row.addView(key, LinearLayout.LayoutParams(0, dp(52), 1f).apply { if (i > 0) marginStart = dp(8) })
            }
            pad.addView(row, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })
        }
        entry.addView(pad, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        val startRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        startRow.addView(pillButton(getString(R.string.clk_save_preset)) {
            val s = typedSeconds()
            if (s > 0) askLabel(getString(R.string.clk_save_preset), "") { label -> store.put(ClockStore.TimerPreset(label = label, seconds = s)) }
        })
        startRow.addView(pillButton(getString(R.string.clk_start), filled = true) {
            val s = typedSeconds()
            if (s > 0) {
                askNotifications()
                Timers.start(this, s, "")
                typed = ""
            }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = dp(12) })
        entry.addView(startRow, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(14) })
        col.addView(entry)
        // saved timers: tap to start, hold to remove
        val presets = store.presets()
        if (presets.isNotEmpty()) {
            gap(col, 14)
            col.addView(PlentyUi.text(this, getString(R.string.clk_saved_timers), 0.85f, textAccent, bold = true).apply { setPadding(dp(4), 0, 0, dp(8)) })
            val flow = com.google.android.material.chip.ChipGroup(this).apply { chipSpacingHorizontal = dp(8); chipSpacingVertical = dp(8) }
            presets.forEach { p ->
                flow.addView(TextView(this).apply {
                    text = if (p.label.isBlank()) hms(p.seconds * 1000L, short = true) else "${p.label} · ${hms(p.seconds * 1000L, short = true)}"
                    textSize = 14f
                    setTypeface(typeface, Typeface.BOLD)
                    setTextColor(PlentyTheme.readableAccent(accent, card, true))
                    background = ripple(card, 20)
                    gravity = Gravity.CENTER
                    minHeight = dp(44)
                    setPadding(dp(16), 0, dp(16), 0)
                    isClickable = true
                    setOnClickListener { askNotifications(); Timers.start(this@MainActivity, p.seconds, p.label) }
                    setOnLongClickListener {
                        PlentyDialogs.show(this@MainActivity, text.toString(), getString(R.string.clk_remove_preset), getString(R.string.clk_remove), { store.delete(p.id) }, getString(android.R.string.cancel))
                        true
                    }
                })
            }
            col.addView(flow)
            col.addView(PlentyUi.text(this, getString(R.string.clk_saved_timers_hint), 0.78f, muted).apply { setPadding(dp(4), dp(8), 0, 0) })
        }
        ticker = { updates.forEach { it() } }
        content.addView(scroller(col))
    }

    private fun typedSeconds(): Int {
        val d = typed.padStart(6, '0')
        return d.substring(0, 2).toInt() * 3600 + d.substring(2, 4).toInt() * 60 + d.substring(4).toInt()
    }

    private fun hms(ms: Long, short: Boolean = false): String {
        val total = (ms + 999) / 1000
        val h = total / 3600
        val m = (total / 60) % 60
        val s = total % 60
        if (short) return when {
            h > 0 && m == 0L -> getString(R.string.clk_h, h)
            h > 0 -> getString(R.string.clk_h_min, h, m)
            s == 0L -> getString(R.string.clk_min, m)
            m == 0L -> getString(R.string.clk_sec, s)
            else -> "%d:%02d".format(m, s)
        }
        return if (h > 0) "%d:%02d:%02d".format(h, m, s) else "%02d:%02d".format(m, s)
    }

    private fun askLabel(title: String, start: String, done: (String) -> Unit) {
        val field = EditText(this).apply { setText(start); setSingleLine(); hint = getString(R.string.clk_label_hint); setTextColor(ink); setHintTextColor(muted) }
        val box = FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        AlertDialog.Builder(this).setTitle(title).setView(box)
            .setPositiveButton(R.string.clk_save) { _, _ -> done(field.text.toString().trim().take(60)) }
            .setNegativeButton(android.R.string.cancel, null).showPlenty(this)
    }

    private fun askNotifications() {
        if (Build.VERSION.SDK_INT >= 33) handlePermission(PERMISSION_POST_NOTIFICATIONS) {}
    }

    // ---- Stopwatch

    private fun drawStopwatch() {
        top.setTitle(getString(R.string.clk_stopwatch))
        top.setSubtitle(null)
        val col = column()
        val running = Stopwatch.running(this)
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = PlentyUi.rounded(this@MainActivity, card, 28)
            setPadding(dp(18), dp(36), dp(18), dp(24))
        }
        val big = TextView(this).apply { setTextColor(ink); typeface = Typeface.create("sans-serif-light", Typeface.NORMAL); gravity = Gravity.CENTER; fit(this, 58f) }
        box.addView(big, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(58f)))
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val elapsed = Stopwatch.elapsed(this)
        buttons.addView(pillButton(getString(if (running) R.string.clk_lap else R.string.clk_reset)) {
            if (running) Stopwatch.lap(this) else Stopwatch.reset(this)
            draw(); tick()
        }.apply { visibility = if (running || elapsed > 0) View.VISIBLE else View.INVISIBLE })
        buttons.addView(roundButton(if (running) R.drawable.clk_ic_pause else R.drawable.clk_ic_play, getString(if (running) R.string.clk_pause else R.string.clk_start), true, 76) {
            if (running) Stopwatch.pause(this) else Stopwatch.start(this)
            draw(); tick()
        }, LinearLayout.LayoutParams(dp(76), dp(76)).apply { marginStart = dp(20) })
        box.addView(buttons, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(20) })
        col.addView(box)
        val laps = Stopwatch.laps(this)
        if (laps.isNotEmpty()) {
            gap(col, 14)
            val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; background = PlentyUi.rounded(this@MainActivity, card, 22); setPadding(dp(18), dp(6), dp(18), dp(6)) }
            val splits = laps.mapIndexed { i, t -> t - (laps.getOrNull(i - 1) ?: 0) }
            val fastest = splits.minOrNull()
            val slowest = splits.maxOrNull()
            laps.indices.reversed().forEach { i ->
                val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; minimumHeight = dp(44) }
                row.addView(PlentyUi.text(this, getString(R.string.clk_lap_n, i + 1), 0.95f, muted), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                val c = when {
                    splits.size > 1 && splits[i] == fastest -> PlentyTheme.readableAccent(0xFF2E9E5B.toInt(), card, true)
                    splits.size > 1 && splits[i] == slowest -> PlentyTheme.readableAccent(0xFFD9534F.toInt(), card, true)
                    else -> ink
                }
                row.addView(PlentyUi.text(this, "+" + Stopwatch.format(splits[i]), 0.95f, c).apply { setPadding(0, 0, dp(18), 0) })
                row.addView(PlentyUi.text(this, Stopwatch.format(laps[i]), 0.95f, ink, bold = true))
                list.addView(row)
            }
            col.addView(list)
        }
        val update = { big.text = Stopwatch.format(Stopwatch.elapsed(this)) }
        update()
        ticker = update
        content.addView(scroller(col))
    }

    companion object {
        const val EXTRA_TAB = "tab"
        const val ALARMS = "alarms"
        const val WORLD = "world"
        const val TIMER = "timer"
        const val STOPWATCH = "stopwatch"
    }
}
