package org.plentysoftware.clock

import org.fossify.commons.extensions.getTimePickerDialogTheme
import org.fossify.commons.extensions.getDatePickerDialogTheme
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.RippleDrawable
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import androidx.appcompat.widget.SwitchCompat
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.PERMISSION_POST_NOTIFICATIONS
import java.time.DayOfWeek
import java.time.format.TextStyle
import java.util.Locale

/** A new alarm, or changing one: the time, the days, a label, the sound, vibration and snooze. */
class AlarmEditActivity : ClockBaseActivity() {
    private val store by lazy { ClockStore.get(this) }
    private val prefs by lazy { ClockPrefs(this) }
    private var alarm = ClockStore.Alarm()
    private var isNew = true

    private val pickSound = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val uri: Uri? = r.data?.let {
            if (Build.VERSION.SDK_INT >= 33) it.getParcelableExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI, Uri::class.java)
            else @Suppress("DEPRECATION") it.getParcelableExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI)
        }
        if (r.resultCode == RESULT_OK) {
            alarm = if (uri == null) alarm.copy(sound = "", soundName = "") else alarm.copy(sound = uri.toString(), soundName = RingtoneManager.getRingtone(this, uri)?.getTitle(this) ?: "")
            draw()
        }
    }

    private val pickMusic = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        val play = r.data?.getStringExtra("play")
        if (r.resultCode == RESULT_OK && !play.isNullOrBlank()) {
            val name = r.data?.getStringExtra("name").orEmpty()
            alarm = alarm.copy(sound = WakeMusic.PREFIX + play, soundName = "Plenty Music: " + name.ifBlank { "music" })
            draw()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = intent.getStringExtra(Alarms.EXTRA_ID)
        store.alarm(id ?: "")?.let { alarm = it; isNew = false }
        if (isNew) {
            // a new alarm starts at the next whole hour
            val now = java.time.LocalTime.now()
            alarm = alarm.copy(hour = (now.hour + 1) % 24, minute = 0)
            intent.getStringExtra("type")?.let { t -> alarm = alarm.copy(type = if (t == ClockStore.WAKE) ClockStore.WAKE else ClockStore.STANDARD) }
            if (intent.getBooleanExtra("in_group", false)) intent.getStringExtra("group")?.let { alarm = alarm.copy(group = it) }
        }
        savedInstanceState?.getString("alarm")?.let { s -> (ClockStore.fromJson(org.json.JSONObject(s)) as? ClockStore.Alarm)?.let { alarm = it } }
        draw()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("alarm", ClockStore.itemJson(alarm).toString())
    }

    override fun onResume() {
        super.onResume()
        val bar = PlentyTheme.shownBarColor(this)
        window.setStatusBarAppearance(bar)
        window.setNavigationBarAppearance(getProperBackgroundColor())
    }

    private val page get() = getProperBackgroundColor()
    private val ink get() = getProperTextColor()
    private val muted get() = PlentyTheme.mix(ink, page, 0.4f)
    private val card get() = PlentyUi.cardColor(this)
    private val accent get() = PlentyTheme.buttonColor(this)
    private val soft get() = PlentyTheme.mix(card, accent, if (PlentyTheme.isDark(this)) 0.28f else 0.2f)
    private fun dp(v: Int) = PlentyUi.dp(this, v)
    private fun ripple(color: Int, radius: Int) = RippleDrawable(
        ColorStateList.valueOf(PlentyTheme.mix(color, if (PlentyTheme.luminance(color) > 0.5) 0xFF000000.toInt() else 0xFFFFFFFF.toInt(), 0.16f)),
        PlentyUi.rounded(this, color, radius), null,
    )

    private val wake get() = alarm.type == ClockStore.WAKE

    private fun draw() {
        val keep = (window.decorView.findViewWithTag<ScrollView>("scroll"))?.scrollY ?: 0
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(page) }
        val top = PlentyTopBar(this)
        top.setTitle(getString(if (isNew) R.string.clk_new_alarm else R.string.clk_change_alarm))
        top.showBack { finish() }
        if (!isNew) top.addAction(R.drawable.clk_ic_close, getString(R.string.clk_delete)) {
            PlentyDialogs.show(this, getString(R.string.clk_delete_alarm), getString(R.string.clk_delete_alarm_sure), getString(R.string.clk_delete), {
                Snooze.cancel(this, alarm.id)
                store.delete(alarm.id)
                finish()
            }, getString(android.R.string.cancel))
        }
        root.addView(top)
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; val side = sidePadding(); setPadding(side, dp(16), side, dp(24)) }

        // what kind: a wake-up alarm (sleep goal, bedtime, morning extras) or a standard one
        val kinds = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; background = PlentyUi.rounded(this@AlarmEditActivity, card, 26); setPadding(dp(4), dp(4), dp(4), dp(4)) }
        listOf(ClockStore.WAKE to R.string.clk_type_wake, ClockStore.STANDARD to R.string.clk_type_standard).forEach { (t, name) ->
            val on = alarm.type == t
            kinds.addView(TextView(this).apply {
                text = getString(name)
                gravity = Gravity.CENTER
                textSize = 15f
                setTypeface(typeface, Typeface.BOLD)
                val bg = if (on) accent else card
                setTextColor(if (on) PlentyTheme.onColor(bg) else ink)
                background = ripple(bg, 22)
                minHeight = dp(48)
                isClickable = true
                contentDescription = getString(name)
                // read out as "selected" by screen readers
                isSelected = on
                setOnClickListener { alarm = alarm.copy(type = t); draw() }
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        col.addView(kinds)
        col.addView(PlentyUi.text(this, getString(if (wake) R.string.clk_type_wake_hint else R.string.clk_type_standard_hint), 0.85f, muted).apply { setPadding(dp(6), dp(8), dp(6), dp(12)) })

        // the time
        val timeBox = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = ripple(card, 28)
            setPadding(dp(18), dp(22), dp(18), dp(20))
            isClickable = true
            setOnClickListener { pickTime() }
            contentDescription = getString(R.string.clk_change_time)
        }
        timeBox.addView(TextView(this).apply {
            text = timeText(alarm.hour, alarm.minute)
            setTextColor(ink)
            typeface = Typeface.create("sans-serif-light", Typeface.NORMAL)
            gravity = Gravity.CENTER
            fit(this, 64f)
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, fitHeight(64f)))
        Alarms.nextAt(alarm.copy(on = true, setAt = System.currentTimeMillis(), skipUntil = 0), System.currentTimeMillis(), rules = Alarms.rules(this).copy(offGroups = emptySet()))?.let {
            timeBox.addView(PlentyUi.text(this, getString(R.string.clk_rings_in, Alarms.untilText(this, it)), 0.9f, PlentyTheme.textAccent(this)))
        }
        col.addView(timeBox)

        if (wake) sleepCard(col)

        // the days
        col.addView(label(getString(R.string.clk_repeat)))
        val days = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for (d in ClockFormat.weekDays(this)) {
            val on = d in alarm.days
            days.addView(TextView(this).apply {
                text = DayOfWeek.of(d).getDisplayName(TextStyle.SHORT, Locale.getDefault()).take(2)
                gravity = Gravity.CENTER
                textSize = 14f
                setTypeface(typeface, Typeface.BOLD)
                val bg = if (on) accent else card
                setTextColor(if (on) PlentyTheme.onColor(bg) else ink)
                background = ripple(bg, 22)
                isClickable = true
                contentDescription = DayOfWeek.of(d).getDisplayName(TextStyle.FULL, Locale.getDefault())
                isSelected = on
                setOnClickListener {
                    alarm = alarm.copy(days = if (on) alarm.days - d else alarm.days + d, date = "")
                    draw()
                }
            }, LinearLayout.LayoutParams(0, dp(48), 1f).apply { if (days.childCount > 0) marginStart = dp(6) })
        }
        col.addView(days)
        val quick = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        listOf(
            getString(R.string.clk_weekdays) to setOf(1, 2, 3, 4, 5),
            getString(R.string.clk_weekends) to setOf(6, 7),
            getString(R.string.clk_every_day) to (1..7).toSet(),
            getString(R.string.clk_once) to emptySet(),
        ).forEach { (name, set) ->
            val on = alarm.days == set && (set.isNotEmpty() || alarm.date.isEmpty())
            quick.addView(TextView(this).apply {
                text = name
                textSize = 13f
                setTypeface(typeface, Typeface.BOLD)
                gravity = Gravity.CENTER
                val bg = if (on) soft else page
                setTextColor(PlentyTheme.readableAccent(accent, bg, true))
                background = ripple(bg, 16)
                minHeight = dp(48)
                setPadding(dp(12), 0, dp(12), 0)
                isClickable = true
                setOnClickListener { alarm = alarm.copy(days = set, date = ""); draw() }
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(4) })
        }
        col.addView(android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(quick) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })

        // label, sound, vibrate, snooze
        col.addView(label(getString(R.string.clk_details)))
        val group = box()
        group.addView(row(getString(R.string.clk_label), alarm.label.ifBlank { getString(R.string.clk_none) }) { askLabel() })
        group.addView(row(getString(R.string.clk_sound), alarm.soundName.ifBlank { prefs.alarmSoundName.ifBlank { getString(R.string.clk_default_sound) } }) { chooseSound() })
        group.addView(toggle(getString(R.string.clk_vibrate), alarm.vibrate) { alarm = alarm.copy(vibrate = it); draw() })
        if (alarm.vibrate) group.addView(row(getString(R.string.clk_vibration_pattern), if (alarm.pattern.isEmpty()) getString(R.string.clk_settings_default, Vibes.name(this, prefs.pattern)) else Vibes.name(this, alarm.pattern)) { choosePattern() })
        group.addView(row(getString(R.string.clk_snooze_length), if (alarm.snooze == 0) getString(R.string.clk_snooze_default, prefs.snoozeMinutes) else getString(R.string.clk_min, alarm.snooze)) { chooseSnooze() })
        col.addView(group)

        // waking up
        col.addView(label(getString(R.string.clk_section_waking)))
        val wakeBox = box()
        if (wake) wakeBox.addView(toggle(getString(R.string.clk_bedtime_reminder), alarm.bedtime, getString(R.string.clk_bedtime_reminder_info, prefs.bedtimeLead)) { alarm = alarm.copy(bedtime = it); draw() })
        wakeBox.addView(row(getString(R.string.clk_challenge), choiceName(alarm.challenge, prefs.challenge, ::challengeName)) { chooseChallenge() })
        wakeBox.addView(row(getString(R.string.clk_awake_check), choiceName(alarm.awake, if (prefs.awakeCheck) "on" else "off", ::onOffName)) {
            chooseDefault(getString(R.string.clk_awake_check), getString(R.string.clk_awake_check_info, prefs.awakeMinutes), alarm.awake, if (prefs.awakeCheck) "on" else "off", ::onOffName) { alarm = alarm.copy(awake = it); draw() }
        })
        wakeBox.addView(row(getString(R.string.clk_readout), choiceName(alarm.readout, if (prefs.readout && wake) "on" else "off", ::onOffName)) {
            chooseDefault(getString(R.string.clk_readout), getString(R.string.clk_readout_alarm_info), alarm.readout, if (prefs.readout && wake) "on" else "off", ::onOffName) { alarm = alarm.copy(readout = it); draw() }
        })
        if (HomeAssistant.lightsReady(this)) wakeBox.addView(toggle(getString(R.string.clk_wake_lights), alarm.lights, getString(R.string.clk_wake_lights_info, prefs.haLead)) { alarm = alarm.copy(lights = it); draw() })
        // a Home Assistant scene as it rings ("Wake up"): offered once Home Assistant is set up or there's a server to ask
        if (alarm.scene.isNotEmpty() || prefs.ha != "off" || org.plentysoftware.connect.Connect.client(this).isJoined) {
            wakeBox.addView(row(getString(R.string.clk_ha_scene), alarm.sceneName.ifBlank { alarm.scene }.ifBlank { getString(R.string.clk_none) }) { chooseScene() })
        }
        col.addView(wakeBox)

        // more: groups, holidays, a set date
        col.addView(label(getString(R.string.clk_more)))
        val more = box()
        more.addView(row(getString(R.string.clk_group), store.group(alarm.group)?.name ?: getString(R.string.clk_none)) { chooseGroup() })
        if (alarm.days.isNotEmpty()) more.addView(toggle(getString(R.string.clk_skip_holidays), alarm.holidays,
            if (prefs.holidaysCalendar < 0) getString(R.string.clk_skip_holidays_none) else getString(R.string.clk_skip_holidays_info, prefs.holidaysName)) { on ->
            alarm = alarm.copy(holidays = on)
            if (on && prefs.holidaysCalendar < 0) toast(R.string.clk_skip_holidays_none)
            draw()
        })
        more.addView(row(getString(R.string.clk_on_a_date), if (alarm.date.isEmpty()) getString(R.string.clk_on_a_date_none) else Alarms.daysText(this, alarm.copy(days = emptySet()))) { pickDate() })
        col.addView(more)

        // save
        col.addView(TextView(this).apply {
            text = getString(R.string.clk_save)
            gravity = Gravity.CENTER
            textSize = 17f
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(PlentyTheme.onColor(accent))
            background = ripple(accent, 28)
            isClickable = true
            setOnClickListener { save() }
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(56)).apply { topMargin = dp(22) })

        val scroll = ScrollView(this).apply { tag = "scroll"; addView(col) }
        root.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        // a new top bar each time it's drawn: it needs the status bar's height again (or its title sits under it)
        androidx.core.view.ViewCompat.requestApplyInsets(root)
        top.colour()
        scroll.post { scroll.scrollTo(0, keep) }
    }

    /** Wake-up alarms: the sleep wheel, the sleep it gives (with its colour), and bedtimes between sleep cycles. */
    private fun sleepCard(col: LinearLayout) {
        col.addView(label(getString(R.string.clk_sleep_goal)))
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = PlentyUi.rounded(this@AlarmEditActivity, card, 28)
            setPadding(dp(16), dp(16), dp(16), dp(16))
        }
        val wakeAt = alarm.hour * 60 + alarm.minute
        val summary = PlentyUi.text(this, "", 1.15f, ink, bold = true).apply { gravity = Gravity.CENTER }
        val words = PlentyUi.text(this, "", 0.9f, muted).apply { gravity = Gravity.CENTER }
        fun show(bed: Int, sleep: Int) {
            val zoneColour = PlentyTheme.readableAccent(Sleep.colour(Sleep.zone(sleep)), card, true)
            summary.text = getString(R.string.clk_sleep_summary, Sleep.hoursText(this, sleep), timeText(bed / 60, bed % 60, 1f).toString())
            summary.setTextColor(zoneColour)
            words.text = Sleep.words(this, sleep)
        }
        // never taller than about half the screen (sideways, a short phone)
        val wheelSize = minOf(dp(280), resources.displayMetrics.widthPixels - sidePadding() * 2 - dp(32), (resources.displayMetrics.heightPixels * 0.5).toInt())
        val bed0 = Math.floorMod(wakeAt - alarm.sleepMinutes, 1440)
        val wheel = SleepWheel(this, PlentyTheme.mix(card, ink, 0.1f), ink, muted, PlentyTheme.mix(card, page, 0.2f), bed0, wakeAt) { bed, w ->
            val sleep = Math.floorMod(w - bed, 1440).let { if (it == 0) 1440 else it }
            alarm = alarm.copy(hour = w / 60, minute = w % 60, sleepMinutes = sleep.coerceIn(60, 16 * 60))
            show(bed, sleep)
        }
        wheel.contentDescription = getString(R.string.clk_sleep_wheel)
        wheel.setOnTouchListener { v, e ->
            // the time and "rings in" above follow once the handle is let go
            if (e.actionMasked == android.view.MotionEvent.ACTION_UP) v.post { draw() }
            false
        }
        box.addView(wheel, LinearLayout.LayoutParams(wheelSize, wheelSize))
        box.addView(summary, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        box.addView(words)
        show(bed0, alarm.sleepMinutes)
        // a quarter of an hour less or more, for anyone who'd rather not drag
        val steps = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
        fun step(label: String, desc: Int, by: Int) = TextView(this).apply {
            text = label
            textSize = 15f
            gravity = Gravity.CENTER
            setTypeface(typeface, Typeface.BOLD)
            setTextColor(PlentyTheme.readableAccent(accent, soft, true))
            background = ripple(soft, 22)
            minHeight = dp(48)
            minWidth = dp(96)
            contentDescription = getString(desc)
            isClickable = true
            setOnClickListener { alarm = alarm.copy(sleepMinutes = (alarm.sleepMinutes + by).coerceIn(60, 16 * 60)); draw() }
        }
        steps.addView(step("− 15 min", R.string.clk_sleep_less, -15))
        steps.addView(step("+ 15 min", R.string.clk_sleep_more, 15), LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = dp(12) })
        box.addView(steps, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        // the sleep calculator: bedtimes that wake you between sleep cycles
        box.addView(PlentyUi.text(this, getString(R.string.clk_sleep_cycles), 0.85f, PlentyTheme.textAccent(this), bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(16), 0, dp(8)) })
        val chips = com.google.android.material.chip.ChipGroup(this).apply { chipSpacingHorizontal = dp(8); chipSpacingVertical = dp(8) }
        Sleep.cycles(alarm.hour, alarm.minute).forEach { (sleep, bed) ->
            chips.addView(TextView(this).apply {
                text = getString(R.string.clk_sleep_cycle_chip, timeText(bed.hour, bed.minute, 1f).toString(), Sleep.hoursText(this@AlarmEditActivity, sleep))
                textSize = 13f
                setTypeface(typeface, Typeface.BOLD)
                val c = PlentyTheme.readableAccent(Sleep.colour(Sleep.zone(sleep)), card, true)
                setTextColor(c)
                background = ripple(PlentyTheme.mix(card, c, 0.14f), 18)
                minHeight = dp(48)
                gravity = Gravity.CENTER
                setPadding(dp(14), 0, dp(14), 0)
                isClickable = true
                setOnClickListener { alarm = alarm.copy(sleepMinutes = sleep + 15); draw() }
            })
        }
        box.addView(chips)
        col.addView(box)
    }

    private fun box() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; background = PlentyUi.rounded(this@AlarmEditActivity, card, 22) }

    private fun toggle(title: String, checked: Boolean, info: String? = null, set: (Boolean) -> Unit) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(18), dp(6), dp(12), dp(6))
        minimumHeight = dp(56)
        val words = LinearLayout(this@AlarmEditActivity).apply { orientation = LinearLayout.VERTICAL }
        words.addView(PlentyUi.text(this@AlarmEditActivity, title, 1f))
        if (info != null) words.addView(PlentyUi.text(this@AlarmEditActivity, info, 0.8f, muted))
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        val sw = SwitchCompat(this@AlarmEditActivity).apply {
            isChecked = checked
            contentDescription = title
            thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(accent, PlentyTheme.mix(card, ink, 0.15f)))
            trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(PlentyTheme.mix(accent, card, 0.5f), PlentyTheme.mix(card, ink, 0.35f)))
            setOnCheckedChangeListener { _, v -> set(v) }
        }
        addView(sw)
        isClickable = true
        background = ripple(card, 22)
        setOnClickListener { sw.toggle() }
    }

    private fun choiceName(own: String, settings: String, name: (String) -> String) =
        if (own == ClockStore.DEFAULT) getString(R.string.clk_settings_default, name(settings)) else name(own)

    private fun challengeName(v: String) = getString(when (v) {
        "type" -> R.string.clk_challenge_type
        "shake" -> R.string.clk_challenge_shake
        else -> R.string.clk_off
    })

    private fun onOffName(v: String) = getString(if (v == "on") R.string.clk_on_title else R.string.clk_off)

    private fun chooseDefault(title: String, info: String?, current: String, settings: String, name: (String) -> String, set: (String) -> Unit) {
        val options = listOf(ClockStore.DEFAULT, "on", "off")
        PlentyDialogs.choose(this, title, info, options.map { o ->
            PlentyChoice(if (o == ClockStore.DEFAULT) getString(R.string.clk_settings_default, name(settings)) else name(o)) { set(o) }
        }, picked = options.indexOf(current))
    }

    private fun chooseChallenge() {
        val options = listOf(ClockStore.DEFAULT, "type", "shake", "off")
        PlentyDialogs.choose(this, getString(R.string.clk_challenge), getString(R.string.clk_challenge_info), options.map { o ->
            val name = if (o == ClockStore.DEFAULT) getString(R.string.clk_settings_default, challengeName(prefs.challenge)) else challengeName(o)
            PlentyChoice(name, if (o == "type") getString(R.string.clk_recommended) else null) { alarm = alarm.copy(challenge = o); draw() }
        }, picked = options.indexOf(alarm.challenge))
    }

    private fun choosePattern() {
        val options = listOf("") + Vibes.ALL
        PlentyDialogs.choose(this, getString(R.string.clk_vibration_pattern), null, options.map { o ->
            val name = if (o.isEmpty()) getString(R.string.clk_settings_default, Vibes.name(this, prefs.pattern)) else Vibes.name(this, o)
            PlentyChoice(name) {
                alarm = alarm.copy(pattern = o)
                Vibes.sample(this, o.ifEmpty { prefs.pattern })
                draw()
            }
        }, picked = options.indexOf(alarm.pattern))
    }

    /**
     * "Start a Home Assistant scene": the scenes (and lights, scripts, switches) an admin ticked in Plenty Connect, by
     * name, or the ones on your own Home Assistant when Clock connects to it directly. None ticked yet: it says who
     * can tick them. Connecting directly (your own address and token) is always there at the end.
     */
    private fun chooseScene() {
        val joined = org.plentysoftware.connect.Connect.client(this).isJoined
        val way = when {
            prefs.ha != "off" -> prefs.ha
            joined -> "server"
            else -> null
        }
        val direct = PlentyChoice(getString(R.string.clk_ha_scene_direct), getString(R.string.clk_ha_scene_direct_info)) {
            org.plentysoftware.settings.PlentySettingsScreen.open(this, ClockSettingsActivity::class.java, ClockSettingsActivity.HA)
        }
        val none = PlentyChoice(getString(R.string.clk_none)) { alarm = alarm.copy(scene = "", sceneName = ""); draw() }
        if (way == null) {
            PlentyDialogs.choose(this, getString(R.string.clk_ha_scene), getString(R.string.clk_ha_scene_none_set_up), listOf(none, direct), picked = if (alarm.scene.isEmpty()) 0 else -1)
            return
        }
        toast(R.string.clk_ha_testing)
        org.fossify.commons.helpers.ensureBackgroundThread {
            val result = try { Result.success(HomeAssistant.entities(applicationContext, way)) } catch (e: Exception) { Result.failure(e) }
            runOnUiThread {
                if (isFinishing || isDestroyed) return@runOnUiThread
                val list = result.getOrNull()
                when {
                    list == null -> PlentyDialogs.choose(this, getString(R.string.clk_ha_scene), result.exceptionOrNull()?.message ?: getString(R.string.clk_ha_failed),
                        listOf(none, direct), picked = if (alarm.scene.isEmpty()) 0 else -1)
                    list.isEmpty() -> PlentyDialogs.choose(this, getString(R.string.clk_ha_scene),
                        getString(if (way == "server") R.string.clk_ha_ask_admin else R.string.clk_ha_none_found),
                        listOf(none) + if (way == "server") listOf(direct) else emptyList(), picked = if (alarm.scene.isEmpty()) 0 else -1)
                    else -> {
                        // scenes first (what an admin is asked to set up), then lights, scripts and switches
                        val sorted = list.sortedWith(compareBy({ if (it.domain == "scene") 0 else 1 }, { HomeAssistant.DOMAINS.indexOf(it.domain) }, { it.name.lowercase() }))
                        val choices = listOf(none) + sorted.map { e ->
                            PlentyChoice(e.name, HomeAssistant.kindName(this, e.domain)) {
                                alarm = alarm.copy(scene = e.id, sceneName = e.name.take(ClockStore.MAX_LABEL))
                                // Home Assistant was off here: it's on now, through Plenty Connect (how the list came)
                                if (prefs.ha == "off") prefs.ha = way
                                draw()
                            }
                        } + if (way == "server") listOf(direct) else emptyList()
                        val at = if (alarm.scene.isEmpty()) 0 else sorted.indexOfFirst { it.id == alarm.scene }.let { if (it < 0) -1 else it + 1 }
                        PlentyDialogs.choose(this, getString(R.string.clk_ha_scene), getString(R.string.clk_ha_scene_info), choices, picked = at)
                    }
                }
            }
        }
    }

    private fun chooseGroup() {
        val groups = store.groups()
        val choices = ArrayList<PlentyChoice>()
        choices.add(PlentyChoice(getString(R.string.clk_none)) { alarm = alarm.copy(group = ""); draw() })
        groups.forEach { g -> choices.add(PlentyChoice(g.name, if (!g.on) getString(R.string.clk_group_is_off) else null) { alarm = alarm.copy(group = g.id); draw() }) }
        choices.add(PlentyChoice(getString(R.string.clk_new_group)) {
            org.plentysoftware.ui.PlentyDialogs.ask(this, getString(R.string.clk_new_group), getString(R.string.clk_group_hint)) { name ->
                val n = name.trim().take(40)
                if (n.isNotEmpty()) {
                    val g = store.groups().firstOrNull { it.name.equals(n, true) } ?: ClockStore.Group(name = n, order = store.groups().size).also { store.put(it) }
                    alarm = alarm.copy(group = g.id)
                    draw()
                }
            }
        })
        PlentyDialogs.choose(this, getString(R.string.clk_group), getString(R.string.clk_group_info), choices,
            picked = if (alarm.group.isEmpty()) 0 else groups.indexOfFirst { it.id == alarm.group }.let { if (it < 0) -1 else it + 1 })
    }

    private fun pickDate() {
        val start = if (alarm.date.isNotEmpty()) java.time.LocalDate.parse(alarm.date) else java.time.LocalDate.now().plusDays(1)
        val d = android.app.DatePickerDialog(this, getDatePickerDialogTheme(), { _, y, m, day ->
            alarm = alarm.copy(date = java.time.LocalDate.of(y, m + 1, day).toString(), days = emptySet())
            draw()
        }, start.year, start.monthValue - 1, start.dayOfMonth)
        d.datePicker.minDate = System.currentTimeMillis() - 1000
        if (alarm.date.isNotEmpty()) d.setButton(android.content.DialogInterface.BUTTON_NEUTRAL, getString(R.string.clk_on_a_date_clear)) { _, _ -> alarm = alarm.copy(date = ""); draw() }
        d.show()
        listOf(android.content.DialogInterface.BUTTON_POSITIVE, android.content.DialogInterface.BUTTON_NEGATIVE, android.content.DialogInterface.BUTTON_NEUTRAL).forEach {
            d.getButton(it)?.apply { setTextColor(PlentyTheme.textAccent(this@AlarmEditActivity)); isAllCaps = false }
        }
    }

    private fun label(s: String) = PlentyUi.text(this, s, 0.85f, PlentyTheme.textAccent(this), bold = true).apply { setPadding(dp(4), dp(20), 0, dp(8)) }

    private fun row(title: String, value: String, onClick: () -> Unit) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(18), dp(6), dp(18), dp(6))
        minimumHeight = dp(56)
        background = ripple(card, 22)
        isClickable = true
        setOnClickListener { onClick() }
        addView(PlentyUi.text(this@AlarmEditActivity, title, 1f), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        addView(PlentyUi.text(this@AlarmEditActivity, value, 0.9f, PlentyTheme.textAccent(this@AlarmEditActivity)).apply { maxLines = 1; maxWidth = dp(180); ellipsize = android.text.TextUtils.TruncateAt.END })
    }

    private fun pickTime() {
        // the same clock face as Plenty Calendar's, in the app's colours (not Android's own blue)
        val picker = android.app.TimePickerDialog(this, getTimePickerDialogTheme(), { _, h, m ->
            alarm = alarm.copy(hour = h, minute = m)
            draw()
        }, alarm.hour, alarm.minute, ClockFormat.is24(this))
        picker.show()
        val accent = PlentyTheme.textAccent(this)
        listOf(android.content.DialogInterface.BUTTON_POSITIVE, android.content.DialogInterface.BUTTON_NEGATIVE).forEach {
            picker.getButton(it)?.apply { setTextColor(accent); isAllCaps = false }
        }
    }

    private fun askLabel() {
        val field = EditText(this).apply {
            setText(alarm.label)
            setSingleLine()
            hint = getString(R.string.clk_label_hint)
            contentDescription = getString(R.string.clk_label)
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
            minHeight = dp(52)
            filters = arrayOf(android.text.InputFilter.LengthFilter(60))
            setTextColor(ink)
            PlentyUi.readableHint(this)
        }
        val box = android.widget.FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        var dialog: AlertDialog? = null
        val save = { alarm = alarm.copy(label = field.text.toString().trim().take(60)); draw() }
        field.setOnEditorActionListener { _, action, _ ->
            if (action == android.view.inputmethod.EditorInfo.IME_ACTION_DONE) { save(); dialog?.dismiss(); true } else false
        }
        dialog = org.plentysoftware.ui.PlentyAlertBuilder(this).setTitle(R.string.clk_label).setView(box)
            .setPositiveButton(R.string.clk_save) { _, _ -> save() }
            .setNegativeButton(android.R.string.cancel, null).show()
        field.requestFocus()
        dialog?.window?.setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_STATE_VISIBLE or android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
    }

    private fun chooseSound() {
        if (!WakeMusic.available(this)) return chooseRingtone()
        PlentyDialogs.choose(this, getString(R.string.clk_sound), null, listOf(
            PlentyChoice(getString(R.string.clk_a_sound), getString(R.string.clk_a_sound_info)) { chooseRingtone() },
            PlentyChoice(getString(R.string.clk_wake_music), getString(R.string.clk_wake_music_info)) {
                try { pickMusic.launch(Intent(WakeMusic.ACTION_PICK).setPackage(WakeMusic.PACKAGE)) } catch (_: Exception) { chooseRingtone() }
            },
        ))
    }

    private fun chooseRingtone() {
        val i = Intent(RingtoneManager.ACTION_RINGTONE_PICKER)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_TYPE, RingtoneManager.TYPE_ALARM)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_TITLE, getString(R.string.clk_sound))
            .putExtra(RingtoneManager.EXTRA_RINGTONE_SHOW_DEFAULT, true)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_SHOW_SILENT, false)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_EXISTING_URI, alarm.sound.takeUnless { it.isEmpty() || WakeMusic.isMusic(it) }?.let { Uri.parse(it) })
        try {
            pickSound.launch(i)
        } catch (_: Exception) {
            toast(R.string.clk_no_sound_picker)
        }
    }

    private fun chooseSnooze() {
        val options = listOf(0) + listOf(5, 10, 15, 20, 30)
        PlentyDialogs.choose(this, getString(R.string.clk_snooze_length), null, options.map { o ->
            PlentyChoice(if (o == 0) getString(R.string.clk_snooze_default, prefs.snoozeMinutes) else getString(R.string.clk_min, o)) { alarm = alarm.copy(snooze = o); draw() }
        }, picked = options.indexOf(alarm.snooze).coerceAtLeast(0))
    }

    private fun save() {
        alarm = alarm.copy(on = true, setAt = System.currentTimeMillis(), skipUntil = 0)
        // a date gone by (left open overnight): back to the next time it comes round
        if (alarm.date.isNotEmpty() && Alarms.nextAt(alarm, System.currentTimeMillis()) == null) alarm = alarm.copy(date = "")
        // a group that's off: this alarm wouldn't ring, so the group's turned on again (it says so)
        store.group(alarm.group)?.takeIf { !it.on }?.let { g ->
            store.put(g.copy(on = true))
            toast(getString(R.string.clk_group_turned_on, g.name))
        }
        store.put(alarm)
        Snooze.cancel(this, alarm.id)
        Alarms.nextAt(alarm, System.currentTimeMillis(), rules = Alarms.rules(this))?.let { toast(getString(R.string.clk_rings_in, Alarms.untilText(this, it))) }
            ?: Alarms.rules(this).pausedUntil?.let { toast(getString(R.string.clk_paused_saved)) }
        if (Build.VERSION.SDK_INT >= 33) handlePermission(PERMISSION_POST_NOTIFICATIONS) { finish() } else finish()
    }
}
