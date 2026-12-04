package org.plentysoftware.clock

import org.fossify.commons.extensions.getTimePickerDialogTheme
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.RippleDrawable
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.text.format.DateFormat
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
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.showPlenty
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

    private fun draw() {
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
        Alarms.nextAt(alarm.copy(on = true, setAt = System.currentTimeMillis(), skipUntil = 0), System.currentTimeMillis())?.let {
            timeBox.addView(PlentyUi.text(this, getString(R.string.clk_rings_in, Alarms.untilText(this, it)), 0.9f, PlentyTheme.textAccent(this)))
        }
        col.addView(timeBox)

        // the days
        col.addView(label(getString(R.string.clk_repeat)))
        val days = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        for (d in 1..7) {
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
                contentDescription = DayOfWeek.of(d).getDisplayName(TextStyle.FULL, Locale.getDefault()) + if (on) ", " + getString(R.string.clk_on) else ""
                setOnClickListener {
                    alarm = alarm.copy(days = if (on) alarm.days - d else alarm.days + d)
                    draw()
                }
            }, LinearLayout.LayoutParams(0, dp(46), 1f).apply { if (d > 1) marginStart = dp(6) })
        }
        col.addView(days)
        val quick = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        listOf(
            getString(R.string.clk_weekdays) to setOf(1, 2, 3, 4, 5),
            getString(R.string.clk_weekends) to setOf(6, 7),
            getString(R.string.clk_every_day) to (1..7).toSet(),
            getString(R.string.clk_once) to emptySet(),
        ).forEach { (name, set) ->
            val on = alarm.days == set
            quick.addView(TextView(this).apply {
                text = name
                textSize = 13f
                setTypeface(typeface, Typeface.BOLD)
                gravity = Gravity.CENTER
                val bg = if (on) soft else page
                setTextColor(PlentyTheme.readableAccent(accent, bg, true))
                background = ripple(bg, 16)
                minHeight = dp(40)
                setPadding(dp(12), 0, dp(12), 0)
                isClickable = true
                setOnClickListener { alarm = alarm.copy(days = set); draw() }
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(4) })
        }
        col.addView(android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(quick) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(8) })

        // label, sound, vibrate, snooze
        col.addView(label(getString(R.string.clk_details)))
        val group = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; background = PlentyUi.rounded(this@AlarmEditActivity, card, 22) }
        group.addView(row(getString(R.string.clk_label), alarm.label.ifBlank { getString(R.string.clk_none) }) { askLabel() })
        group.addView(row(getString(R.string.clk_sound), alarm.soundName.ifBlank { prefs.alarmSoundName.ifBlank { getString(R.string.clk_default_sound) } }) { chooseSound() })
        group.addView(LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(18), dp(6), dp(12), dp(6))
            minimumHeight = dp(56)
            addView(PlentyUi.text(this@AlarmEditActivity, getString(R.string.clk_vibrate), 1f), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            addView(SwitchCompat(this@AlarmEditActivity).apply {
                isChecked = alarm.vibrate
                contentDescription = getString(R.string.clk_vibrate)
                thumbTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(accent, PlentyTheme.mix(card, ink, 0.15f)))
                trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(PlentyTheme.mix(accent, card, 0.5f), PlentyTheme.mix(card, ink, 0.35f)))
                setOnCheckedChangeListener { _, v -> alarm = alarm.copy(vibrate = v) }
            })
        })
        group.addView(row(getString(R.string.clk_snooze_length), if (alarm.snooze == 0) getString(R.string.clk_snooze_default, prefs.snoozeMinutes) else getString(R.string.clk_min, alarm.snooze)) { chooseSnooze() })
        col.addView(group)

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

        root.addView(ScrollView(this).apply { addView(col) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        top.colour()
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
        }, alarm.hour, alarm.minute, DateFormat.is24HourFormat(this))
        picker.show()
        val accent = PlentyTheme.textAccent(this)
        listOf(android.content.DialogInterface.BUTTON_POSITIVE, android.content.DialogInterface.BUTTON_NEGATIVE).forEach {
            picker.getButton(it)?.apply { setTextColor(accent); isAllCaps = false }
        }
    }

    private fun askLabel() {
        val field = EditText(this).apply { setText(alarm.label); setSingleLine(); hint = getString(R.string.clk_label_hint); setTextColor(ink); setHintTextColor(muted) }
        val box = android.widget.FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        AlertDialog.Builder(this).setTitle(R.string.clk_label).setView(box)
            .setPositiveButton(R.string.clk_save) { _, _ -> alarm = alarm.copy(label = field.text.toString().trim().take(60)); draw() }
            .setNegativeButton(android.R.string.cancel, null).showPlenty(this)
    }

    private fun chooseSound() {
        if (!WakeMusic.available(this)) return chooseRingtone()
        PlentyDialogs.choose(this, getString(R.string.clk_sound), null, listOf(
            PlentyChoice("A sound", "A ringtone or alarm sound on this phone") { chooseRingtone() },
            PlentyChoice("Music from Plenty Music", "A playlist, your liked songs or a mix, getting louder slowly. If it can't play, the alarm sound rings instead.") {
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
        val names = options.map { if (it == 0) getString(R.string.clk_snooze_default, prefs.snoozeMinutes) else getString(R.string.clk_min, it) }
        AlertDialog.Builder(this).setTitle(R.string.clk_snooze_length)
            .setSingleChoiceItems(names.toTypedArray(), options.indexOf(alarm.snooze).coerceAtLeast(0)) { d, i -> alarm = alarm.copy(snooze = options[i]); d.dismiss(); draw() }
            .showPlenty(this)
    }

    private fun save() {
        alarm = alarm.copy(on = true, setAt = System.currentTimeMillis(), skipUntil = 0)
        store.put(alarm)
        Snooze.cancel(this, alarm.id)
        Alarms.nextAt(alarm, System.currentTimeMillis())?.let { toast(getString(R.string.clk_rings_in, Alarms.untilText(this, it))) }
        if (Build.VERSION.SDK_INT >= 33) handlePermission(PERMISSION_POST_NOTIFICATIONS) { finish() } else finish()
    }
}
