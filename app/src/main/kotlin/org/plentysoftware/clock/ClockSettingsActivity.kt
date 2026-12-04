package org.plentysoftware.clock

import android.app.Activity
import android.content.Intent
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.result.contract.ActivityResultContracts
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.fossify.commons.extensions.toast

/** Plenty Clock's settings: alarms and timers first, then the pages every Plenty app has. */
class ClockSettingsActivity : ClockBaseActivity() {
    private lateinit var screen: PlentySettingsScreen
    private val prefs by lazy { ClockPrefs(this) }
    private var picking = "alarm"

    private val pickSound = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        if (r.resultCode != RESULT_OK) return@registerForActivityResult
        val uri: Uri? = r.data?.let {
            if (Build.VERSION.SDK_INT >= 33) it.getParcelableExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI, Uri::class.java)
            else @Suppress("DEPRECATION") it.getParcelableExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI)
        }
        val name = uri?.let { RingtoneManager.getRingtone(this, it)?.getTitle(this) } ?: ""
        if (picking == "alarm") {
            prefs.alarmSound = uri?.toString() ?: ""
            prefs.alarmSoundName = name
        } else {
            prefs.timerSound = uri?.toString() ?: ""
            prefs.timerSoundName = name
        }
        screen.draw()
    }

    /** Calendar access for "Next calendar event": on only if it's given. */
    private val askCalendar = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        prefs.nextEvent = ok
        if (!ok) {
            // asked before and refused for good: Android won't ask again, so say where to allow it
            if (!shouldShowRequestPermissionRationale(android.Manifest.permission.READ_CALENDAR)) {
                toast(R.string.clk_calendar_refused)
                try {
                    startActivity(Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
                } catch (_: Exception) {
                }
            }
        }
        screen.draw()
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
    }

    private fun s(id: Int) = getString(id)

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN -> main()
        ALARMS -> alarms()
        TIMERS -> timers()
        WORLD -> world()
        ABOUT -> about()
        ConnectPage.ID -> ConnectPage.page(
            activity = this,
            kinds = listOf(ClockSync.ALARMS to s(R.string.clk_sync_kind)),
            syncNow = {
                toast(org.fossify.commons.R.string.plenty_connect_syncing)
                ClockSync.maybeSync(this, force = true) { problem ->
                    runOnUiThread {
                        toast(problem ?: s(org.fossify.commons.R.string.plenty_connect_sync_done))
                        if (!isDestroyed) screen.draw()
                    }
                }
            },
            redraw = { screen.draw() },
        )
        else -> SharedPages.shared(this, id) { screen.draw() }
    }

    private fun main(): SettingsPage {
        SharedPages.issuesUrl = "$REPO/issues"
        return SharedPages.main(
            context = this,
            icon = R.drawable.clk_ic_alarm,
            description = s(R.string.clk_settings_desc),
            appSections = listOf(
                SettingsSection(
                    s(R.string.clk_section_clock), listOf(
                        SettingsRow.Page(s(R.string.clk_alarms), R.drawable.clk_ic_alarm, ALARMS, summary = { getString(R.string.clk_snooze_short, prefs.snoozeMinutes) }),
                        SettingsRow.Page(s(R.string.clk_timer_and_stopwatch), R.drawable.clk_ic_timer, TIMERS),
                        SettingsRow.Page(s(R.string.clk_world), R.drawable.clk_ic_world, WORLD),
                    )
                ),
            ),
            // ringing over the lock screen is a notification setting of Android's: it's here too, with the app's notifications
            notificationRows = listOf(fullScreenRow()),
            helpUrl = "$REPO#readme",
            aboutPage = ABOUT,
        )
    }

    private fun fullScreenRow() = SettingsRow.Action(s(R.string.clk_full_screen), s(R.string.clk_full_screen_info), value = {
        s(if (Build.VERSION.SDK_INT < 34 || getSystemService(android.app.NotificationManager::class.java).canUseFullScreenIntent()) R.string.clk_allowed else R.string.clk_not_allowed)
    }) { a ->
        if (Build.VERSION.SDK_INT >= 34) open(a, Intent(android.provider.Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT, Uri.parse("package:$packageName")))
    }

    private fun alarms() = SettingsPage(
        ALARMS, s(R.string.clk_alarms), R.drawable.clk_ic_alarm, s(R.string.clk_alarms_desc), listOf(
            SettingsSection(
                s(R.string.clk_when_it_rings), listOf(
                    SettingsRow.Action(s(R.string.clk_sound), s(R.string.clk_sound_info), value = { prefs.alarmSoundName.ifBlank { s(R.string.clk_phone_sound) } }, icon = R.drawable.clk_ic_volume) {
                        picking = "alarm"
                        pick(RingtoneManager.TYPE_ALARM, prefs.alarmSound)
                    },
                    SettingsRow.Toggle(s(R.string.clk_louder), s(R.string.clk_louder_info), get = { prefs.louderSlowly }, set = { prefs.louderSlowly = it }),
                    SettingsRow.Choice(
                        s(R.string.clk_snooze_length), null,
                        options = { listOf(5, 10, 15, 20, 30).map { it to getString(R.string.clk_min, it) } },
                        get = { prefs.snoozeMinutes }, set = { prefs.snoozeMinutes = it },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_silence_after), s(R.string.clk_silence_after_info),
                        options = { listOf(5, 10, 15, 20, 30).map { it to getString(R.string.clk_min, it) } + (0 to s(R.string.clk_never)) },
                        get = { prefs.silenceAfter }, set = { prefs.silenceAfter = it },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_volume_buttons), s(R.string.clk_volume_buttons_info),
                        options = { listOf("snooze" to s(R.string.clk_snooze), "stop" to s(R.string.clk_stop), "volume" to s(R.string.clk_change_volume)) },
                        get = { prefs.volumeButtons }, set = { prefs.volumeButtons = it },
                    ),
                )
            ),
            SettingsSection(
                s(R.string.clk_make_sure), listOf(
                    SettingsRow.Note(s(R.string.clk_make_sure_note)),
                    SettingsRow.Action(s(R.string.clk_exact_alarms), s(R.string.clk_exact_alarms_info), value = {
                        s(if (Build.VERSION.SDK_INT < 31 || getSystemService(android.app.AlarmManager::class.java).canScheduleExactAlarms()) R.string.clk_allowed else R.string.clk_not_allowed)
                    }) { a ->
                        if (Build.VERSION.SDK_INT >= 31) open(a, Intent(android.provider.Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, Uri.parse("package:$packageName")))
                    },
                    fullScreenRow(),
                    SettingsRow.Action(s(R.string.clk_battery), s(R.string.clk_battery_info)) { a ->
                        open(a, Intent(android.provider.Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
                    },
                )
            ),
            SettingsSection(
                s(R.string.clk_on_alarms_tab), listOf(
                    SettingsRow.Toggle(s(R.string.clk_next_event), s(R.string.clk_next_event_info), get = { NextEvent.shown(this) }, set = { on ->
                        when {
                            !on -> prefs.nextEvent = false
                            NextEvent.allowed(this) -> prefs.nextEvent = true
                            // calendar access is asked for only now, when it's turned on
                            else -> askCalendar.launch(android.Manifest.permission.READ_CALENDAR)
                        }
                    }),
                )
            ),
        )
    )

    private fun timers() = SettingsPage(
        TIMERS, s(R.string.clk_timer_and_stopwatch), R.drawable.clk_ic_timer, s(R.string.clk_timers_desc), listOf(
            SettingsSection(
                null, listOf(
                    SettingsRow.Action(s(R.string.clk_timer_sound), null, value = { prefs.timerSoundName.ifBlank { s(R.string.clk_phone_sound) } }, icon = R.drawable.clk_ic_volume) {
                        picking = "timer"
                        pick(RingtoneManager.TYPE_ALARM, prefs.timerSound)
                    },
                    SettingsRow.Note(s(R.string.clk_timers_note)),
                )
            ),
        )
    )

    private fun world() = SettingsPage(
        WORLD, s(R.string.clk_world), R.drawable.clk_ic_world, s(R.string.clk_world_desc), listOf(
            SettingsSection(
                null, listOf(
                    SettingsRow.Toggle(s(R.string.clk_home_city), s(R.string.clk_home_city_info), get = { prefs.homeCity }, set = { prefs.homeCity = it }),
                )
            ),
        )
    )

    private fun pick(type: Int, current: String) {
        val i = Intent(RingtoneManager.ACTION_RINGTONE_PICKER)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_TYPE, type)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_SHOW_DEFAULT, true)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_SHOW_SILENT, false)
            .putExtra(RingtoneManager.EXTRA_RINGTONE_EXISTING_URI, current.ifEmpty { null }?.let { Uri.parse(it) })
        try {
            pickSound.launch(i)
        } catch (_: Exception) {
            toast(R.string.clk_no_sound_picker)
        }
    }

    private fun about() = SettingsPage(
        ABOUT, s(R.string.clk_about), org.fossify.commons.R.drawable.plenty_ic_about, s(R.string.clk_about_desc), listOf(
            SettingsSection(
                null, listOf(
                    SettingsRow.Action(s(R.string.clk_version), value = { BuildConfig.VERSION_NAME }) {},
                    SettingsRow.Action(s(R.string.clk_licence), value = { "GPL-3.0" }) { open(it, "$REPO/blob/main/LICENSE") },
                    SettingsRow.Action(s(R.string.clk_source), value = { REPO.removePrefix("https://") }) { open(it, REPO) },
                )
            ),
            SettingsSection(null, listOf(SettingsRow.Note(s(R.string.clk_privacy)))),
        )
    )

    private fun open(activity: Activity, url: String) = open(activity, Intent(Intent.ACTION_VIEW, Uri.parse(url)))

    private fun open(activity: Activity, intent: Intent) {
        try {
            activity.startActivity(intent)
        } catch (_: Exception) {
        }
    }

    companion object {
        const val ALARMS = "alarms"
        const val TIMERS = "timers"
        const val WORLD = "world"
        const val ABOUT = "about"
        private const val REPO = "https://github.com/plentysoftware/plenty-clock"
    }
}
