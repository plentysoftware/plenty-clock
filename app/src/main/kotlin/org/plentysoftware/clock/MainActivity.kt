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
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.activities.BaseSimpleActivity
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getDatePickerDialogTheme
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
        if (ClockFormat.is24(this)) return "%d:%02d".format(hour, minute)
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
    private lateinit var options: View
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
        options = top.addAction(R.drawable.clk_ic_options, getString(R.string.clk_options)) { optionsMenu() }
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
        if (savedInstanceState == null) shortcut(intent)
    }

    /** A long-press shortcut on the app icon (see Shortcuts), or a quick-settings or widget tap. */
    private fun shortcut(i: Intent?) {
        if (i?.action != Shortcuts.ACTION) return
        when (i.getStringExtra("do")) {
            "new_alarm" -> startActivity(Intent(this, AlarmEditActivity::class.java))
            "stopwatch" -> {
                Stopwatch.start(this)
                tab = STOPWATCH
                bottom.select(STOPWATCH)
            }
            "timer" -> {
                // a shortcut's timer (any app can send this screen an intent: only a sensible length and name are taken)
                val secs = i.getIntExtra("seconds", 0)
                if (secs in 1..100 * 3600) {
                    askNotifications()
                    Timers.start(this, secs, i.getStringExtra("label").orEmpty().take(ClockStore.MAX_LABEL))
                }
                tab = TIMER
                bottom.select(TIMER)
            }
            "nightstand" -> startActivity(Intent(this, NightstandActivity::class.java))
        }
        draw()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("tab", tab)
        outState.putString("typed", typed)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        intent.getStringExtra(EXTRA_TAB)?.let { open(it); bottom.select(it) }
        shortcut(intent)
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
        options.visibility = if (tab == ALARMS) View.VISIBLE else View.GONE
        val busy = (tab == TIMER && (Timers.all(this).any { it.running } || Intervals.running(this))) || (tab == STOPWATCH && Stopwatch.running(this))
        if (prefs.keepScreenOn && busy) window.addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        else window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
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
            ALARMS -> PlentyDialogs.choose(this, getString(R.string.clk_new_alarm), null, listOf(
                PlentyChoice(getString(R.string.clk_type_wake), getString(R.string.clk_type_wake_hint)) {
                    startActivity(Intent(this, AlarmEditActivity::class.java).putExtra("type", ClockStore.WAKE).withGroup())
                },
                PlentyChoice(getString(R.string.clk_type_standard), getString(R.string.clk_type_standard_hint)) {
                    startActivity(Intent(this, AlarmEditActivity::class.java).putExtra("type", ClockStore.STANDARD).withGroup())
                },
            ))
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
        Alarms.rules(this).pausedUntil?.let { until ->
            col.addView(notice(getString(R.string.clk_paused_until, dateText(until))) { resumeAlarms() })
            gap(col, 10)
        }
        nextEvent?.let { e ->
            col.addView(eventCard(e))
            gap(col, 10)
        }
        val groups = store.groups()
        if (groups.isNotEmpty() && alarms.isNotEmpty()) {
            col.addView(groupChips(groups))
            gap(col, 10)
        }
        alarms.filter { shownGroup == null || it.group == shownGroup }.forEach { a ->
            col.addView(alarmCard(a))
            gap(col, 10)
        }
        content.addView(scroller(col))
    }

    /** The group whose alarms are shown (null: all). */
    private var shownGroup: String? = null

    private fun Intent.withGroup() = apply { shownGroup?.let { putExtra("in_group", true).putExtra("group", it) } }

    /**
     * Alarm groups along the top of the list: All, then each group with its switch. Tap a group to see only its
     * alarms; its switch turns them all on or off at once. Hold a group to rename or remove it.
     */
    private fun groupChips(groups: List<ClockStore.Group>): View {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        fun chip(label: String, selected: Boolean, onClick: () -> Unit) = TextView(this).apply {
            text = label
            textSize = 14f
            setTypeface(typeface, Typeface.BOLD)
            gravity = Gravity.CENTER
            val bg = if (selected) accent else card
            setTextColor(if (selected) PlentyTheme.onColor(bg) else ink)
            background = ripple(bg, 20)
            minHeight = dp(48)
            setPadding(dp(16), 0, dp(16), 0)
            isClickable = true
            isSelected = selected
            setOnClickListener { onClick() }
        }
        val lp = { LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(8) } }
        row.addView(chip(getString(R.string.clk_all_alarms), shownGroup == null) { shownGroup = null; draw() }, lp())
        groups.forEach { g ->
            val box = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                val sel = shownGroup == g.id
                val bg = if (sel) soft else card
                background = ripple(bg, 20)
                setPadding(dp(14), 0, dp(6), 0)
                minimumHeight = dp(48)
                isSelected = sel
                isClickable = true
                setOnClickListener { shownGroup = if (sel) null else g.id; draw() }
                setOnLongClickListener { groupMenu(g); true }
                contentDescription = g.name
            }
            box.addView(PlentyUi.text(this, g.name, 0.95f, if (g.on) ink else muted, bold = true))
            box.addView(SwitchCompat(this).apply {
                isChecked = g.on
                contentDescription = getString(R.string.clk_group_on_for, g.name)
                thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(accent, PlentyTheme.mix(card, ink, 0.15f)))
                trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(PlentyTheme.mix(accent, card, 0.5f), PlentyTheme.mix(card, ink, 0.35f)))
                setOnCheckedChangeListener { _, on ->
                    store.put(g.copy(on = on))
                    this@MainActivity.toast(getString(if (on) R.string.clk_group_now_on else R.string.clk_group_now_off, g.name))
                }
            })
            row.addView(box, lp())
        }
        row.addView(chip("+ " + getString(R.string.clk_group), false) { newGroup() }, lp())
        return android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(row) }
    }

    private fun newGroup(then: ((ClockStore.Group) -> Unit)? = null) {
        org.plentysoftware.ui.PlentyDialogs.ask(this, getString(R.string.clk_new_group), getString(R.string.clk_group_hint), note = getString(R.string.clk_group_info)) { name ->
            val n = name.trim().take(40)
            if (n.isEmpty()) return@ask
            val g = store.groups().firstOrNull { it.name.equals(n, true) } ?: ClockStore.Group(name = n, order = store.groups().size).also { store.put(it) }
            then?.invoke(g)
        }
    }

    private fun groupMenu(g: ClockStore.Group) {
        PlentyDialogs.choose(this, g.name, null, listOf(
            PlentyChoice(getString(R.string.clk_rename)) {
                org.plentysoftware.ui.PlentyDialogs.ask(this, getString(R.string.clk_rename), getString(R.string.clk_group_hint), g.name) { n ->
                    if (n.isNotBlank()) store.put(g.copy(name = n.trim().take(40)))
                }
            },
            PlentyChoice(getString(R.string.clk_remove_group), getString(R.string.clk_remove_group_info), danger = true) {
                store.together {
                    store.alarms().filter { it.group == g.id }.forEach { store.put(it.copy(group = "")) }
                    store.delete(g.id)
                }
                if (shownGroup == g.id) shownGroup = null
            },
        ))
    }

    /** The options on the Alarms tab: pause every alarm, a quick nap, nightstand, a new group. */
    private fun optionsMenu() {
        val paused = Alarms.rules(this).pausedUntil
        PlentyDialogs.choose(this, getString(R.string.clk_options), null, listOfNotNull(
            if (paused == null) PlentyChoice(getString(R.string.clk_pause_all), getString(R.string.clk_pause_all_info)) { pauseAlarms() }
            else PlentyChoice(getString(R.string.clk_resume_all), getString(R.string.clk_paused_until, dateText(paused))) { resumeAlarms() },
            PlentyChoice(getString(R.string.clk_nap), getString(R.string.clk_nap_info)) { nap() },
            PlentyChoice(getString(R.string.clk_nightstand), getString(R.string.clk_nightstand_info)) { startActivity(Intent(this, NightstandActivity::class.java)) },
            PlentyChoice(getString(R.string.clk_new_group), getString(R.string.clk_group_info)) { newGroup() },
        ))
    }

    private fun dateText(d: java.time.LocalDate): String = DateFormat.format(
        DateFormat.getBestDateTimePattern(Locale.getDefault(), "EEEdMMM"), java.util.Date.from(d.atStartOfDay(ZoneId.systemDefault()).toInstant())
    ).toString()

    /** Every alarm paused until a day (holidays): they all ring again from that day, by themselves. */
    private fun pauseAlarms() {
        val start = java.time.LocalDate.now().plusDays(7)
        val d = android.app.DatePickerDialog(this, getDatePickerDialogTheme(), { _, y, m, day ->
            val until = java.time.LocalDate.of(y, m + 1, day)
            prefs.pausedUntil = until.toString()
            Alarms.schedule(this)
            org.plentysoftware.connect.ConnectSync.soon(this)
            toast(getString(R.string.clk_paused_until, dateText(until)))
            draw()
        }, start.year, start.monthValue - 1, start.dayOfMonth)
        d.setTitle(getString(R.string.clk_pause_until_title))
        d.datePicker.minDate = System.currentTimeMillis() + 24 * 3600_000L
        d.show()
        listOf(android.content.DialogInterface.BUTTON_POSITIVE, android.content.DialogInterface.BUTTON_NEGATIVE).forEach {
            d.getButton(it)?.apply { setTextColor(textAccent); isAllCaps = false }
        }
    }

    private fun resumeAlarms() {
        prefs.pausedUntil = ""
        Alarms.schedule(this)
        org.plentysoftware.connect.ConnectSync.soon(this)
        toast(R.string.clk_alarms_resumed)
        draw()
    }

    /** A quick nap: a one-off alarm in so many minutes. */
    private fun nap() {
        val mins = listOf(10, 15, 20, 30, 45, 60, 90)
        PlentyDialogs.choose(this, getString(R.string.clk_nap), getString(R.string.clk_nap_info), mins.map { m ->
            PlentyChoice(getString(R.string.clk_min, m)) {
                val at = ZonedDateTime.now().plusMinutes(m.toLong())
                val a = ClockStore.Alarm(hour = at.hour, minute = at.minute, label = getString(R.string.clk_nap_label), setAt = System.currentTimeMillis())
                store.put(a)
                Alarms.nextAt(a, System.currentTimeMillis())?.let { toast(getString(R.string.clk_rings_in, Alarms.untilText(this, it))) }
            }
        })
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
        val tags = listOfNotNull(
            if (a.type == ClockStore.WAKE) "☀ " + getString(R.string.clk_type_wake_short) else null,
            a.label.ifBlank { null },
            store.group(a.group)?.let { g -> g.name + if (!g.on) " (" + getString(R.string.clk_off).lowercase() + ")" else "" },
        )
        if (tags.isNotEmpty()) left.addView(PlentyUi.text(this, tags.joinToString(" · "), 0.9f, muted).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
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
            for (d in ClockFormat.weekDays(this)) {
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
        val groupOff = store.group(a.group)?.on == false
        val extra = when {
            snoozed > 0 -> getString(R.string.clk_snoozed_until, timeText(snoozed, small = 1f))
            a.on && groupOff -> getString(R.string.clk_group_off_note)
            a.on && a.skipUntil > System.currentTimeMillis() -> getString(R.string.clk_skipping_next)
            a.on && a.holidays && a.days.isNotEmpty() && prefs.holidaysCalendar >= 0 -> getString(R.string.clk_skips_holidays)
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
            Alarms.nextAt(a, System.currentTimeMillis(), rules = Alarms.rules(this))?.let { store.put(a.copy(skipUntil = it)) }
            Unit
        })
        if (skipping) options.add(getString(R.string.clk_dont_skip) to { store.put(a.copy(skipUntil = 0)) })
        options.add(getString(R.string.clk_duplicate) to { store.put(a.copy(id = java.util.UUID.randomUUID().toString(), rev = 0)) })
        options.add(getString(R.string.clk_move_to_group) to {
            val groups = store.groups()
            PlentyDialogs.choose(this, getString(R.string.clk_group), null,
                listOf(PlentyChoice(getString(R.string.clk_none)) { store.put(a.copy(group = "")) }) +
                    groups.map { g -> PlentyChoice(g.name) { store.put(a.copy(group = g.id)) } } +
                    PlentyChoice(getString(R.string.clk_new_group)) { newGroup { g -> store.put(a.copy(group = g.id)) } },
                picked = if (a.group.isEmpty()) 0 else groups.indexOfFirst { it.id == a.group }.let { if (it < 0) -1 else it + 1 })
            Unit
        })
        options.add(getString(R.string.clk_share_with_someone) to { ClockShare.send(this, listOf(a)) })
        PlentyDialogs.choose(this, a.label.ifBlank { timeText(a.hour, a.minute, 1f).toString() }, null,
            options.map { (name, run) -> PlentyChoice(name) { run() } } +
                PlentyChoice(getString(R.string.clk_delete), danger = true) {
                    Snooze.cancel(this, a.id)
                    store.delete(a.id)
                })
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
        val dayLines = ArrayList<Pair<TextView, String>>()
        val cities = store.cities()
        // compare times: slide to any time today or tomorrow (or yesterday) and see it everywhere
        val compare = cardBox()
        val compareHead = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        compareHead.addView(PlentyUi.text(this, getString(R.string.clk_compare_times), 0.95f, PlentyTheme.readableAccent(accent, card, true), bold = true), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        val nowButton = pillButton(getString(R.string.clk_now)) { worldOffset = 0; draw() }
        nowButton.visibility = if (worldOffset == 0) View.INVISIBLE else View.VISIBLE
        compareHead.addView(nowButton)
        compare.addView(compareHead)
        val shiftWords = PlentyUi.text(this, "", 0.9f, muted)
        compare.addView(shiftWords)
        val seek = android.widget.SeekBar(this).apply {
            max = 192
            progress = 96 + worldOffset / 15
            progressTintList = ColorStateList.valueOf(accent)
            thumbTintList = ColorStateList.valueOf(accent)
            contentDescription = getString(R.string.clk_compare_times)
        }
        compare.addView(seek, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(48)))
        col.addView(compare)
        gap(col, 14)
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
            val dayLine = PlentyUi.text(this, "", 0.82f, muted)
            left.addView(dayLine)
            dayLines.add(dayLine to c.zone)
            box.addView(left, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            val t = TextView(this).apply { textSize = 30f; setTextColor(ink); typeface = Typeface.create("sans-serif-light", Typeface.NORMAL) }
            box.addView(t)
            times.add(t to c.zone)
            col.addView(box)
            gap(col, 10)
        }
        val update = {
            val now = System.currentTimeMillis() + worldOffset * 60_000L
            big.text = timeText(now)
            date.text = Instant.ofEpochMilli(now).atZone(here).format(DateTimeFormatter.ofLocalizedDate(FormatStyle.FULL))
            times.forEach { (v, z) -> v.text = timeText(now, ZoneId.of(z)) }
            dayLines.forEach { (v, z) -> v.text = Zones.dayText(this, z, now) + " · " + Zones.offsetText(this, z, now) }
            shiftWords.text = if (worldOffset == 0) getString(R.string.clk_compare_hint)
            else getString(R.string.clk_compare_at, (if (worldOffset > 0) "+" else "−") + Sleep.hoursText(this, kotlin.math.abs(worldOffset)), timeText(now, small = 1f).toString())
            face.zone = here
            face.shift = worldOffset * 60_000L
            face.invalidate()
        }
        seek.setOnSeekBarChangeListener(object : android.widget.SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(sb: android.widget.SeekBar?, p: Int, fromUser: Boolean) {
                if (!fromUser) return
                worldOffset = (p - 96) * 15
                nowButton.visibility = if (worldOffset == 0) View.INVISIBLE else View.VISIBLE
                update()
            }
            override fun onStartTrackingTouch(sb: android.widget.SeekBar?) {}
            override fun onStopTrackingTouch(sb: android.widget.SeekBar?) {}
        })
        update()
        ticker = update
        content.addView(scroller(col))
    }

    /** Compare times: minutes from now shown on the World tab (0: now). */
    private var worldOffset = 0

    private fun cityMenu(c: ClockStore.City) {
        val list = store.cities()
        val i = list.indexOfFirst { it.id == c.id }
        val options = ArrayList<Pair<String, () -> Unit>>()
        if (i > 0) options.add(getString(R.string.clk_move_up) to { reorder(list, i, i - 1) })
        if (i < list.size - 1) options.add(getString(R.string.clk_move_down) to { reorder(list, i, i + 1) })
        options.add(getString(R.string.clk_share_with_someone) to { ClockShare.send(this, listOf(c)) })
        PlentyDialogs.choose(this, c.name, null, options.map { (name, run) -> PlentyChoice(name) { run() } } +
            PlentyChoice(getString(R.string.clk_remove), danger = true) { store.delete(c.id) })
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
            contentDescription = getString(R.string.clk_search_cities)
            setSingleLine()
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_FLAG_CAP_WORDS
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH
            minHeight = dp(52)
            setTextColor(ink)
            PlentyUi.readableHint(this)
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
        // the search box stays above the keyboard; the list gets shorter instead
        box.getChildAt(1).layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, minOf(dp(340), resources.displayMetrics.heightPixels / 3))
        dialog = org.plentysoftware.ui.PlentyAlertBuilder(this).setTitle(getString(R.string.clk_add_city)).setView(box).setNegativeButton(android.R.string.cancel, null).show()
        dialog?.window?.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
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
                sub.text = (if (t.running) getString(R.string.clk_ends_at, timeText(t.endsAt, small = 1f)) else getString(R.string.clk_paused)) +
                    if (t.repeat) "\n" + getString(R.string.clk_repeats_round, t.rounds + 1) else ""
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
        // a name, and repeating, for the timer about to start
        val extras = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        extras.addView(pillButton(if (newLabel.isBlank()) getString(R.string.clk_add_name) else "✎ " + newLabel) {
            askLabel(getString(R.string.clk_timer_name), newLabel) { newLabel = it; draw() }
        })
        extras.addView(pillButton((if (newRepeat) "✓ " else "") + getString(R.string.clk_repeat_timer), filled = false) { newRepeat = !newRepeat; draw() }.apply {
            contentDescription = getString(R.string.clk_repeat_timer) + ", " + getString(if (newRepeat) R.string.clk_on_title else R.string.clk_off)
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = dp(8) })
        entry.addView(extras, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        val startRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        startRow.addView(pillButton(getString(R.string.clk_save_preset)) {
            val s = typedSeconds()
            if (s > 0) askLabel(getString(R.string.clk_save_preset), newLabel) { label ->
                store.put(ClockStore.TimerPreset(label = label, seconds = s, repeat = newRepeat, order = (store.presets().maxOfOrNull { it.order } ?: -1) + 1))
                toast(R.string.clk_preset_saved)
            } else toast(R.string.clk_type_a_time)
        })
        startRow.addView(pillButton(getString(R.string.clk_start), filled = true) {
            val s = typedSeconds()
            if (s > 0) {
                askNotifications()
                Timers.start(this, s, newLabel, repeat = newRepeat)
                typed = ""
                newLabel = ""
                newRepeat = false
            } else toast(R.string.clk_type_a_time)
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = dp(12) })
        entry.addView(startRow, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(14) })
        col.addView(entry)
        // saved timers: tap to start, hold for more (change, move, remove); + Add makes a new one
        val presets = store.presets()
        gap(col, 14)
        val presetHead = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), 0, 0, dp(8)) }
        presetHead.addView(PlentyUi.text(this, getString(R.string.clk_saved_timers), 0.85f, textAccent, bold = true), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        col.addView(presetHead)
        val flow = com.google.android.material.chip.ChipGroup(this).apply { chipSpacingHorizontal = dp(8); chipSpacingVertical = dp(8) }
        presets.forEach { p ->
            flow.addView(TextView(this).apply {
                text = presetText(p)
                textSize = 14f
                setTypeface(typeface, Typeface.BOLD)
                setTextColor(PlentyTheme.readableAccent(accent, card, true))
                background = ripple(card, 20)
                gravity = Gravity.CENTER
                minHeight = dp(48)
                setPadding(dp(16), 0, dp(16), 0)
                isClickable = true
                contentDescription = getString(R.string.clk_start_timer, text)
                setOnClickListener { askNotifications(); Timers.start(this@MainActivity, p.seconds, p.label, p.repeat, p.sound) }
                setOnLongClickListener { presetMenu(p); true }
            })
        }
        flow.addView(TextView(this).apply {
            text = "+ " + getString(R.string.clk_add)
            textSize = 14f
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(PlentyTheme.onColor(accent))
            background = ripple(accent, 20)
            gravity = Gravity.CENTER
            minHeight = dp(48)
            setPadding(dp(18), 0, dp(18), 0)
            isClickable = true
            contentDescription = getString(R.string.clk_add_saved_timer)
            setOnClickListener { editPreset(null) }
        })
        col.addView(flow)
        col.addView(PlentyUi.text(this, getString(R.string.clk_saved_timers_hint), 0.78f, muted).apply { setPadding(dp(4), dp(8), 0, 0) })

        // the interval timer
        gap(col, 14)
        col.addView(intervalCard(updates))
        ticker = { updates.forEach { it() } }
        content.addView(scroller(col))
    }

    /** The timer being set up on the Timer tab: its name, and whether it repeats. */
    private var newLabel = ""
    private var newRepeat = false

    private fun presetText(p: ClockStore.TimerPreset) =
        (if (p.repeat) "↻ " else "") + if (p.label.isBlank()) hms(p.seconds * 1000L, short = true) else "${p.label} · ${hms(p.seconds * 1000L, short = true)}"

    private fun presetMenu(p: ClockStore.TimerPreset) {
        val list = store.presets()
        val i = list.indexOfFirst { it.id == p.id }
        PlentyDialogs.choose(this, presetText(p), null, listOfNotNull(
            PlentyChoice(getString(R.string.clk_start)) { askNotifications(); Timers.start(this, p.seconds, p.label, p.repeat, p.sound) },
            PlentyChoice(getString(R.string.clk_change)) { editPreset(p) },
            if (i > 0) PlentyChoice(getString(R.string.clk_move_earlier)) { reorderPresets(list, i, i - 1) } else null,
            if (i < list.size - 1) PlentyChoice(getString(R.string.clk_move_later)) { reorderPresets(list, i, i + 1) } else null,
            PlentyChoice(getString(R.string.clk_remove), danger = true) { store.delete(p.id) },
        ))
    }

    private fun reorderPresets(list: List<ClockStore.TimerPreset>, from: Int, to: Int) {
        val m = list.toMutableList()
        val p = m.removeAt(from)
        m.add(to, p)
        store.together { m.forEachIndexed { n, t -> if (t.order != n) store.put(t.copy(order = n)) } }
    }

    /** The saved timer being changed, for the sound picker's answer. */
    private var soundFor: ClockStore.TimerPreset? = null

    private val pickPresetSound = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult()) { r ->
        val p = soundFor ?: return@registerForActivityResult
        if (r.resultCode != RESULT_OK) return@registerForActivityResult
        val uri: android.net.Uri? = r.data?.let {
            if (Build.VERSION.SDK_INT >= 33) it.getParcelableExtra(android.media.RingtoneManager.EXTRA_RINGTONE_PICKED_URI, android.net.Uri::class.java)
            else @Suppress("DEPRECATION") it.getParcelableExtra(android.media.RingtoneManager.EXTRA_RINGTONE_PICKED_URI)
        }
        val name = uri?.let { android.media.RingtoneManager.getRingtone(this, it)?.getTitle(this) }.orEmpty()
        editPreset(p.copy(sound = uri?.toString().orEmpty(), soundName = name), changed = true)
    }

    /** Adding a saved timer ([p] null) or changing one: its name, length, sound and whether it repeats. */
    private fun editPreset(p: ClockStore.TimerPreset?, changed: Boolean = false) {
        var t = p ?: ClockStore.TimerPreset(seconds = 300, order = (store.presets().maxOfOrNull { it.order } ?: -1) + 1)
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(8), dp(20), 0) }
        val name = EditText(this).apply {
            setText(t.label)
            setSingleLine()
            hint = getString(R.string.clk_label_hint)
            contentDescription = getString(R.string.clk_label)
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
            filters = arrayOf(android.text.InputFilter.LengthFilter(60))
            minHeight = dp(52)
            setTextColor(ink)
            PlentyUi.readableHint(this)
        }
        box.addView(name)
        val pickers = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        fun picker(max: Int, value: Int, unit: String) = android.widget.NumberPicker(this).apply {
            minValue = 0
            maxValue = max
            this.value = value
            wrapSelectorWheel = true
            contentDescription = unit
        }.also { np ->
            val c = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL }
            c.addView(np)
            c.addView(PlentyUi.text(this, unit, 0.85f, muted))
            pickers.addView(c, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        val h = picker(99, t.seconds / 3600, getString(R.string.clk_hours_unit))
        val m = picker(59, (t.seconds / 60) % 60, getString(R.string.clk_minutes_unit))
        val sec = picker(59, t.seconds % 60, getString(R.string.clk_seconds_unit))
        box.addView(pickers)
        val repeat = SwitchCompat(this).apply {
            text = getString(R.string.clk_repeat_timer)
            isChecked = t.repeat
            setTextColor(ink)
            minHeight = dp(52)
        }
        box.addView(repeat)
        box.addView(PlentyUi.text(this, getString(R.string.clk_repeat_timer_info), 0.8f, muted))
        val sound = pillButton(getString(R.string.clk_sound) + ": " + t.soundName.ifBlank { getString(R.string.clk_timer_sound_default) }) {}
        box.addView(sound, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        fun current() = t.copy(label = name.text.toString().trim().take(60), seconds = h.value * 3600 + m.value * 60 + sec.value, repeat = repeat.isChecked)
        var dialog: AlertDialog? = null
        sound.setOnClickListener {
            soundFor = current()
            dialog?.dismiss()
            val i = Intent(android.media.RingtoneManager.ACTION_RINGTONE_PICKER)
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_TYPE, android.media.RingtoneManager.TYPE_ALARM)
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_SHOW_DEFAULT, true)
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_SHOW_SILENT, false)
                .putExtra(android.media.RingtoneManager.EXTRA_RINGTONE_EXISTING_URI, t.sound.ifEmpty { null }?.let { android.net.Uri.parse(it) })
            try { pickPresetSound.launch(i) } catch (_: Exception) { toast(R.string.clk_no_sound_picker) }
        }
        dialog = org.plentysoftware.ui.PlentyAlertBuilder(this).setTitle(getString(if (p == null && !changed) R.string.clk_add_saved_timer else R.string.clk_change_saved_timer)).setView(ScrollView(this).apply { addView(box) })
            .setPositiveButton(R.string.clk_save) { _, _ ->
                t = current()
                if (t.seconds <= 0) toast(R.string.clk_type_a_time) else store.put(t)
            }
            .setNegativeButton(android.R.string.cancel, null).show()
        dialog?.window?.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
    }

    /** The interval timer card: work, rest and rounds, then Start; while it runs, where it's up to and Stop. */
    private fun intervalCard(updates: ArrayList<() -> Unit>): View {
        val box = cardBox()
        box.addView(PlentyUi.text(this, getString(R.string.clk_intervals), 1.05f, ink, bold = true))
        box.addView(PlentyUi.text(this, getString(R.string.clk_intervals_info), 0.82f, muted).apply { setPadding(0, dp(2), 0, dp(10)) })
        if (Intervals.running(this)) {
            val phase = PlentyUi.text(this, "", 1.1f, ink, bold = true).apply { gravity = Gravity.CENTER }
            val left = TextView(this).apply { setTextColor(ink); typeface = Typeface.create("sans-serif-light", Typeface.NORMAL); gravity = Gravity.CENTER; fit(this, 52f) }
            box.addView(phase)
            box.addView(left, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(52f)))
            box.addView(pillButton(getString(R.string.clk_stop), filled = true) { Intervals.stop(this); draw() }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
            val update = {
                val p = Intervals.now(this)
                if (p == null || p.done) {
                    phase.text = getString(R.string.clk_intervals_done)
                    left.text = "0:00"
                } else {
                    phase.text = getString(if (p.work) R.string.clk_interval_work_round else R.string.clk_interval_rest_round, p.round, Intervals.rounds(this))
                    phase.setTextColor(if (p.work) PlentyTheme.readableAccent(0xFF2E9E5B.toInt(), card, true) else PlentyTheme.readableAccent(0xFFE0A82E.toInt(), card, true))
                    left.text = hms(p.leftMs)
                }
            }
            update()
            updates.add(update)
            return box
        }
        fun stepper(title: String, value: String, minus: () -> Unit, plus: () -> Unit) = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(52)
            addView(PlentyUi.text(this@MainActivity, title, 1f), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(roundButton(R.drawable.clk_ic_minus, getString(R.string.clk_less, title), false, 48) { minus() })
            addView(PlentyUi.text(this@MainActivity, value, 1.05f, ink, bold = true).apply { gravity = Gravity.CENTER; minWidth = dp(76) })
            addView(roundButton(R.drawable.clk_ic_add, getString(R.string.clk_more_of, title), false, 48) { plus() })
        }
        fun secs(v: Int) = if (v % 60 == 0) getString(R.string.clk_min, v / 60) else if (v >= 60) "%d:%02d".format(v / 60, v % 60) else getString(R.string.clk_sec, v)
        fun stepOf(v: Int) = if (v < 60) 5 else 15
        box.addView(stepper(getString(R.string.clk_interval_work), secs(prefs.intervalWork), { prefs.intervalWork = (prefs.intervalWork - stepOf(prefs.intervalWork - 1)).coerceAtLeast(5); draw() }, { prefs.intervalWork = (prefs.intervalWork + stepOf(prefs.intervalWork)).coerceAtMost(3600); draw() }))
        box.addView(stepper(getString(R.string.clk_interval_rest), secs(prefs.intervalRest), { prefs.intervalRest = (prefs.intervalRest - stepOf(prefs.intervalRest - 1)).coerceAtLeast(0); draw() }, { prefs.intervalRest = (prefs.intervalRest + stepOf(prefs.intervalRest)).coerceAtMost(3600); draw() }))
        box.addView(stepper(getString(R.string.clk_interval_rounds), prefs.intervalRounds.toString(), { prefs.intervalRounds = (prefs.intervalRounds - 1).coerceAtLeast(1); draw() }, { prefs.intervalRounds = (prefs.intervalRounds + 1).coerceAtMost(99); draw() }))
        val total = prefs.intervalRounds * prefs.intervalWork + (prefs.intervalRounds - 1) * prefs.intervalRest
        box.addView(PlentyUi.text(this, getString(R.string.clk_intervals_total, hms(total * 1000L)), 0.85f, muted).apply { setPadding(0, dp(6), 0, 0) })
        box.addView(pillButton(getString(R.string.clk_start), filled = true) { askNotifications(); Intervals.start(this); draw(); tick() }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(10) })
        return box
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
        val field = EditText(this).apply {
            setText(start)
            setSingleLine()
            hint = getString(R.string.clk_label_hint)
            contentDescription = title
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
            filters = arrayOf(android.text.InputFilter.LengthFilter(60))
            minHeight = dp(52)
            setTextColor(ink)
            PlentyUi.readableHint(this)
        }
        val box = FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        var dialog: AlertDialog? = null
        field.setOnEditorActionListener { _, action, _ ->
            if (action == android.view.inputmethod.EditorInfo.IME_ACTION_DONE) { done(field.text.toString().trim().take(60)); dialog?.dismiss(); true } else false
        }
        dialog = org.plentysoftware.ui.PlentyAlertBuilder(this).setTitle(title).setView(box)
            .setPositiveButton(R.string.clk_save) { _, _ -> done(field.text.toString().trim().take(60)) }
            .setNegativeButton(android.R.string.cancel, null).show()
        field.requestFocus()
        dialog?.window?.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE or android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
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
        // three equal slots, so the play button sits in the middle of the screen: Lap or Reset on the left, Save on
        // the right once it's stopped
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val elapsed = Stopwatch.elapsed(this)
        fun slot(v: View?, gravity: Int) = FrameLayout(this).apply { if (v != null) addView(v, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, gravity)) }
        val left = if (running || elapsed > 0) pillButton(getString(if (running) R.string.clk_lap else R.string.clk_reset)) {
            if (running) Stopwatch.lap(this) else Stopwatch.reset(this)
            draw(); tick()
        } else null
        val right = if (!running && elapsed > 0) pillButton(getString(R.string.clk_save)) { saveStopwatch() } else null
        buttons.addView(slot(left, Gravity.CENTER_VERTICAL or Gravity.END), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        buttons.addView(roundButton(if (running) R.drawable.clk_ic_pause else R.drawable.clk_ic_play, getString(if (running) R.string.clk_pause else R.string.clk_start), true, 76) {
            if (running) Stopwatch.pause(this) else Stopwatch.start(this)
            draw(); tick()
        }, LinearLayout.LayoutParams(dp(76), dp(76)).apply { marginStart = dp(16); marginEnd = dp(16) })
        buttons.addView(slot(right, Gravity.CENTER_VERTICAL or Gravity.START), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        box.addView(buttons, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(20) })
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
        // saved times
        val saved = store.savedTimes()
        if (saved.isNotEmpty()) {
            gap(col, 14)
            col.addView(PlentyUi.text(this, getString(R.string.clk_saved_times), 0.85f, textAccent, bold = true).apply { setPadding(dp(4), 0, 0, dp(8)) })
            val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; background = PlentyUi.rounded(this@MainActivity, card, 22) }
            saved.forEach { t ->
                list.addView(LinearLayout(this).apply {
                    orientation = LinearLayout.HORIZONTAL
                    gravity = Gravity.CENTER_VERTICAL
                    minimumHeight = dp(56)
                    setPadding(dp(18), dp(8), dp(18), dp(8))
                    background = ripple(card, 22)
                    isClickable = true
                    setOnClickListener { savedTimeMenu(t) }
                    val words = LinearLayout(this@MainActivity).apply { orientation = LinearLayout.VERTICAL }
                    words.addView(PlentyUi.text(this@MainActivity, t.name, 1f, ink, bold = true).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END })
                    words.addView(PlentyUi.text(this@MainActivity, savedDate(t.at) + if (t.laps.isNotEmpty()) " · " + resources.getQuantityString(R.plurals.clk_laps, t.laps.size, t.laps.size) else "", 0.82f, muted))
                    addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                    addView(PlentyUi.text(this@MainActivity, Stopwatch.format(t.total), 1f, ink))
                })
            }
            col.addView(list)
        }
        val update = { big.text = Stopwatch.format(Stopwatch.elapsed(this)) }
        update()
        ticker = update
        content.addView(scroller(col))
    }

    private fun savedDate(at: Long) = DateFormat.format(DateFormat.getBestDateTimePattern(Locale.getDefault(), "EEEdMMM"), java.util.Date(at)).toString() +
        ", " + timeText(at, small = 1f)

    /** Save laps and time: named ("Morning run"), kept with your other saved times (and on Plenty Connect). */
    private fun saveStopwatch() {
        val total = Stopwatch.elapsed(this)
        val laps = Stopwatch.laps(this)
        val suggested = getString(R.string.clk_saved_default_name, DateFormat.format(DateFormat.getBestDateTimePattern(Locale.getDefault(), "dMMM"), java.util.Date()).toString())
        org.plentysoftware.ui.PlentyDialogs.ask(this, getString(R.string.clk_save_laps), getString(R.string.clk_save_laps_hint), suggested) { name ->
            store.put(ClockStore.SavedTime(name = name.trim().ifBlank { suggested }.take(60), total = total, laps = laps))
            toast(R.string.clk_saved)
        }
    }

    private fun savedText(t: ClockStore.SavedTime): String {
        val sb = StringBuilder()
        sb.append(t.name).append('\n').append(savedDate(t.at)).append('\n')
        sb.append(getString(R.string.clk_total_time, Stopwatch.format(t.total))).append('\n')
        t.laps.forEachIndexed { i, at -> sb.append(getString(R.string.clk_lap_n, i + 1)).append(": +").append(Stopwatch.format(at - (t.laps.getOrNull(i - 1) ?: 0))).append("  (").append(Stopwatch.format(at)).append(")\n") }
        return sb.toString().trim()
    }

    private val saveFile = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        val t = exporting ?: return@registerForActivityResult
        if (uri == null) return@registerForActivityResult
        try {
            contentResolver.openOutputStream(uri, "wt")?.use { out ->
                val sb = StringBuilder("lap,split,time\n")
                t.laps.forEachIndexed { i, at -> sb.append(i + 1).append(',').append(Stopwatch.format(at - (t.laps.getOrNull(i - 1) ?: 0))).append(',').append(Stopwatch.format(at)).append('\n') }
                sb.append("total,,").append(Stopwatch.format(t.total)).append('\n')
                out.write(sb.toString().toByteArray())
            }
            toast(R.string.clk_saved)
        } catch (_: Exception) {
            toast(R.string.clk_couldnt_save)
        }
    }
    private var exporting: ClockStore.SavedTime? = null

    private fun savedTimeMenu(t: ClockStore.SavedTime) {
        PlentyDialogs.choose(this, t.name, savedText(t), listOf(
            PlentyChoice(getString(R.string.clk_share)) {
                try {
                    startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, savedText(t)), t.name))
                } catch (_: Exception) {
                }
            },
            PlentyChoice(getString(R.string.clk_save_as_file)) {
                exporting = t
                try { saveFile.launch(t.name.replace(Regex("[^A-Za-z0-9 _.-]"), "").ifBlank { "stopwatch" } + ".csv") } catch (_: Exception) {}
            },
            PlentyChoice(getString(R.string.clk_rename)) {
                org.plentysoftware.ui.PlentyDialogs.ask(this, getString(R.string.clk_rename), getString(R.string.clk_save_laps_hint), t.name) { n -> if (n.isNotBlank()) store.put(t.copy(name = n.trim().take(60))) }
            },
            PlentyChoice(getString(R.string.clk_delete), danger = true) { store.delete(t.id) },
        ))
    }

    companion object {
        const val EXTRA_TAB = "tab"
        const val ALARMS = "alarms"
        const val WORLD = "world"
        const val TIMER = "timer"
        const val STOPWATCH = "stopwatch"
    }
}
