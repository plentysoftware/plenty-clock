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
import org.plentysoftware.ui.showPlenty
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.ask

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

    /** What calendar access is being asked for: "event" (Next calendar event), "holidays" or "readout". */
    private var calendarFor = "event"

    /** Calendar access for "Next calendar event", the holidays calendar or the read-out: on only if it's given. */
    private val askCalendar = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
        when (calendarFor) {
            "event" -> prefs.nextEvent = ok
            "holidays" -> if (ok) chooseHolidays()
        }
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
        RINGING -> ringing()
        WAKING -> waking()
        READOUT -> readout()
        TIMERS -> timers()
        WORLD -> world()
        BEDSIDE -> bedside()
        HA -> homeAssistant()
        PERMISSIONS -> permissions()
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
                        SettingsRow.Page(s(R.string.clk_ringing), R.drawable.clk_ic_bell, RINGING),
                        SettingsRow.Page(s(R.string.clk_section_waking), R.drawable.clk_ic_sun, WAKING),
                        SettingsRow.Page(s(R.string.clk_timer_and_stopwatch), R.drawable.clk_ic_timer, TIMERS),
                        SettingsRow.Page(s(R.string.clk_world), R.drawable.clk_ic_world, WORLD),
                        SettingsRow.Page(s(R.string.clk_bedside), R.drawable.clk_ic_moon, BEDSIDE),
                        SettingsRow.Page(s(R.string.clk_home_assistant), R.drawable.clk_ic_home, HA, summary = { haSummary() }),
                        // until Permissions is its own section in every Plenty app (on the Plenty Connect list)
                        SettingsRow.Page(s(R.string.clk_permissions), R.drawable.clk_ic_shield, PERMISSIONS, summary = { permissionsSummary() }),
                    )
                ),
            ),
            notificationRows = listOf(
                SettingsRow.Choice(
                    s(R.string.clk_upcoming_notice), s(R.string.clk_upcoming_notice_info),
                    options = { listOf(0 to s(R.string.clk_off), 30 to getString(R.string.clk_min, 30), 60 to getString(R.string.clk_hours, 1), 120 to getString(R.string.clk_hours, 2), 180 to getString(R.string.clk_hours, 3)) },
                    get = { prefs.upcoming }, set = { prefs.upcoming = it; Alarms.schedule(this) },
                ),
                SettingsRow.Choice(
                    s(R.string.clk_bedtime_when), s(R.string.clk_bedtime_when_info),
                    options = { listOf(0 to s(R.string.clk_at_bedtime)) + listOf(15, 30, 45, 60).map { it to getString(R.string.clk_min_before, it) } },
                    get = { prefs.bedtimeLead }, set = { prefs.bedtimeLead = it; Alarms.schedule(this) },
                ),
            ),
            helpUrl = "$REPO#readme",
            aboutPage = ABOUT,
        )
    }

    private fun allowedText(ok: Boolean) = s(if (ok) R.string.clk_allowed else R.string.clk_not_allowed)

    private fun fullScreenOk() = Build.VERSION.SDK_INT < 34 || getSystemService(android.app.NotificationManager::class.java).canUseFullScreenIntent()
    private fun exactOk() = Build.VERSION.SDK_INT < 31 || getSystemService(android.app.AlarmManager::class.java).canScheduleExactAlarms()
    private fun notificationsOk() = Build.VERSION.SDK_INT < 33 || checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == android.content.pm.PackageManager.PERMISSION_GRANTED
    private fun batteryOk() = getSystemService(android.os.PowerManager::class.java)?.isIgnoringBatteryOptimizations(packageName) == true

    private fun permissionsSummary(): String {
        val missing = listOf(notificationsOk(), fullScreenOk(), exactOk()).count { !it }
        return if (missing == 0) s(R.string.clk_all_allowed) else resources.getQuantityString(R.plurals.clk_need_allowing, missing, missing)
    }

    /**
     * Permissions: what Android lets Clock do, each with whether it's allowed and a tap to change it. The first three
     * are what make alarms ring properly; calendar access is only for the extras that use it.
     */
    private fun permissions() = SettingsPage(
        PERMISSIONS, s(R.string.clk_permissions), R.drawable.clk_ic_shield, s(R.string.clk_permissions_desc), listOf(
            SettingsSection(
                s(R.string.clk_make_sure), listOf(
                    SettingsRow.Action(s(R.string.clk_perm_notifications), s(R.string.clk_perm_notifications_info), value = { allowedText(notificationsOk()) }) { a ->
                        open(a, Intent(android.provider.Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(android.provider.Settings.EXTRA_APP_PACKAGE, packageName))
                    },
                    SettingsRow.Action(s(R.string.clk_full_screen), s(R.string.clk_full_screen_info), value = { allowedText(fullScreenOk()) }) { a ->
                        if (Build.VERSION.SDK_INT >= 34) open(a, Intent(android.provider.Settings.ACTION_MANAGE_APP_USE_FULL_SCREEN_INTENT, Uri.parse("package:$packageName")))
                    },
                    SettingsRow.Action(s(R.string.clk_exact_alarms), s(R.string.clk_exact_alarms_info), value = { allowedText(exactOk()) }) { a ->
                        if (Build.VERSION.SDK_INT >= 31) open(a, Intent(android.provider.Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, Uri.parse("package:$packageName")))
                    },
                    SettingsRow.Action(s(R.string.clk_battery), s(R.string.clk_battery_info), value = { s(if (batteryOk()) R.string.clk_unrestricted else R.string.clk_optimised) }) { a ->
                        open(a, Intent(android.provider.Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
                    },
                )
            ),
            SettingsSection(
                s(R.string.clk_for_extras), listOf(
                    SettingsRow.Action(s(R.string.clk_perm_calendar), s(R.string.clk_perm_calendar_info), value = { allowedText(NextEvent.allowed(this)) }) { a ->
                        open(a, Intent(android.provider.Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
                    },
                    SettingsRow.Note(s(R.string.clk_perm_note)),
                )
            ),
        )
    )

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
                        s(R.string.clk_vibration_pattern), s(R.string.clk_vibration_pattern_info),
                        options = { Vibes.ALL.map { it to Vibes.name(this, it) } },
                        get = { prefs.pattern }, set = { prefs.pattern = it; Vibes.sample(this, it) },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_silence_after), s(R.string.clk_silence_after_info),
                        options = { listOf(5, 10, 15, 20, 30).map { it to getString(R.string.clk_min, it) } + (0 to s(R.string.clk_never)) },
                        get = { prefs.silenceAfter }, set = { prefs.silenceAfter = it },
                    ),
                )
            ),
            SettingsSection(
                s(R.string.clk_snooze), listOf(
                    SettingsRow.Choice(
                        s(R.string.clk_snooze_length), null,
                        options = { listOf(1, 3, 5, 7, 9, 10, 15, 20, 30).map { it to getString(R.string.clk_min, it) } },
                        get = { prefs.snoozeMinutes }, set = { prefs.snoozeMinutes = it },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_snooze_limit), s(R.string.clk_snooze_limit_info),
                        options = { listOf(0 to s(R.string.clk_no_limit)) + listOf(1, 2, 3, 5, 10).map { it to resources.getQuantityString(R.plurals.clk_snoozes, it, it) } },
                        get = { prefs.snoozeLimit }, set = { prefs.snoozeLimit = it },
                    ),
                    SettingsRow.Toggle(s(R.string.clk_snooze_shorter), s(R.string.clk_snooze_shorter_info), get = { prefs.snoozeShorter }, set = { prefs.snoozeShorter = it }),
                )
            ),
            SettingsSection(
                s(R.string.clk_skipping), listOf(
                    SettingsRow.Action(s(R.string.clk_holidays_calendar), s(R.string.clk_holidays_calendar_info), value = { prefs.holidaysName.ifBlank { s(R.string.clk_none) } }) {
                        if (Holidays.allowed(this)) chooseHolidays() else {
                            calendarFor = "holidays"
                            askCalendar.launch(android.Manifest.permission.READ_CALENDAR)
                        }
                    },
                    SettingsRow.Action(s(R.string.clk_pause_row), s(R.string.clk_paused_info), value = {
                        prefs.pausedUntil.ifBlank { null }?.let { s(R.string.clk_until) + " " + it } ?: s(R.string.clk_not_paused)
                    }) {
                        if (prefs.pausedUntil.isNotBlank()) {
                            prefs.pausedUntil = ""
                            Alarms.schedule(this)
                            toast(R.string.clk_alarms_resumed)
                            screen.draw()
                        } else startActivity(Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.ALARMS))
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
                            else -> {
                                calendarFor = "event"
                                askCalendar.launch(android.Manifest.permission.READ_CALENDAR)
                            }
                        }
                    }),
                )
            ),
        )
    )

    /** The holidays calendar: any calendar on the phone (Plenty Calendar's holidays, a public holidays one). */
    private fun chooseHolidays() {
        val cals = Holidays.calendars(this)
        val choices = listOf(org.plentysoftware.ui.PlentyChoice(s(R.string.clk_none)) {
            prefs.holidaysCalendar = -1
            prefs.holidaysName = ""
            afterHolidays()
        }) + cals.map { c ->
            org.plentysoftware.ui.PlentyChoice((if (c.id == prefs.holidaysCalendar) "✓ " else "") + c.name, c.account.ifBlank { null }) {
                prefs.holidaysCalendar = c.id
                prefs.holidaysName = c.name
                afterHolidays()
            }
        }
        org.plentysoftware.ui.PlentyDialogs.choose(this, s(R.string.clk_holidays_calendar), if (cals.isEmpty()) s(R.string.clk_holidays_none_found) else s(R.string.clk_holidays_pick), choices)
    }

    private fun afterHolidays() {
        org.fossify.commons.helpers.ensureBackgroundThread {
            Holidays.refresh(this, force = true)
            runOnUiThread {
                Alarms.schedule(this)
                if (!isDestroyed) screen.draw()
            }
        }
    }

    private fun ringing() = SettingsPage(
        RINGING, s(R.string.clk_ringing), R.drawable.clk_ic_bell, s(R.string.clk_ringing_desc), listOf(
            SettingsSection(
                s(R.string.clk_ringing_screen), listOf(
                    SettingsRow.Choice(
                        s(R.string.clk_stop_by), s(R.string.clk_stop_by_info),
                        options = { listOf("swipe" to s(R.string.clk_stop_by_swipe), "tap" to s(R.string.clk_stop_by_tap)) },
                        get = { prefs.stopBy }, set = { prefs.stopBy = it },
                    ),
                    SettingsRow.Toggle(s(R.string.clk_big_ringing), s(R.string.clk_big_ringing_info), get = { prefs.bigRinging }, set = { prefs.bigRinging = it }),
                )
            ),
            SettingsSection(
                s(R.string.clk_without_looking), listOf(
                    SettingsRow.Choice(
                        s(R.string.clk_volume_buttons), s(R.string.clk_volume_buttons_info),
                        options = { listOf("snooze" to s(R.string.clk_snooze), "stop" to s(R.string.clk_stop), "volume" to s(R.string.clk_change_volume)) },
                        get = { prefs.volumeButtons }, set = { prefs.volumeButtons = it },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_flip), s(R.string.clk_flip_info),
                        options = { listOf("off" to s(R.string.clk_off), "snooze" to s(R.string.clk_snooze), "stop" to s(R.string.clk_stop)) },
                        get = { prefs.flip }, set = { prefs.flip = it },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_shake_snooze), s(R.string.clk_shake_snooze_info),
                        options = { listOf("off" to s(R.string.clk_off), "snooze" to s(R.string.clk_snooze)) },
                        get = { prefs.shake }, set = { prefs.shake = it },
                    ),
                )
            ),
        )
    )

    private fun challengeName(v: String) = s(when (v) {
        "type" -> R.string.clk_challenge_type
        "shake" -> R.string.clk_challenge_shake
        else -> R.string.clk_off
    })

    private fun waking() = SettingsPage(
        WAKING, s(R.string.clk_section_waking), R.drawable.clk_ic_sun, s(R.string.clk_waking_desc), listOf(
            SettingsSection(
                s(R.string.clk_challenge), listOf(
                    SettingsRow.Choice(
                        s(R.string.clk_challenge), s(R.string.clk_challenge_info),
                        options = { listOf("off" to s(R.string.clk_off), "type" to s(R.string.clk_challenge_type) + " (" + s(R.string.clk_recommended).lowercase() + ")", "shake" to s(R.string.clk_challenge_shake)) },
                        get = { prefs.challenge }, set = { prefs.challenge = it },
                    ),
                    SettingsRow.Choice(
                        s(R.string.clk_shakes_needed), null,
                        options = { listOf(15, 30, 50, 80).map { it to it.toString() } },
                        get = { prefs.shakes }, set = { prefs.shakes = it },
                        visible = { prefs.challenge == "shake" },
                    ),
                )
            ),
            SettingsSection(
                s(R.string.clk_after_it_rings), listOf(
                    SettingsRow.Toggle(s(R.string.clk_awake_check), getString(R.string.clk_awake_check_info, prefs.awakeMinutes), get = { prefs.awakeCheck }, set = { prefs.awakeCheck = it }),
                    SettingsRow.Choice(
                        s(R.string.clk_awake_after), null,
                        options = { listOf(2, 3, 5, 10).map { it to getString(R.string.clk_min, it) } },
                        get = { prefs.awakeMinutes }, set = { prefs.awakeMinutes = it },
                        visible = { prefs.awakeCheck },
                    ),
                    SettingsRow.Page(s(R.string.clk_readout), R.drawable.clk_ic_speak, READOUT, summary = { s(if (prefs.readout) R.string.clk_on_title else R.string.clk_off) }),
                )
            ),
            SettingsSection(null, listOf(SettingsRow.Note(s(R.string.clk_waking_note)))),
        )
    )

    private fun readout() = SettingsPage(
        READOUT, s(R.string.clk_readout), R.drawable.clk_ic_speak, s(R.string.clk_readout_desc), listOf(
            SettingsSection(
                null, listOf(
                    SettingsRow.Toggle(s(R.string.clk_readout_on), s(R.string.clk_readout_on_info), get = { prefs.readout }, set = { prefs.readout = it; Alarms.schedule(this) }),
                    SettingsRow.Action(s(R.string.clk_readout_try), icon = R.drawable.clk_ic_play) { Readout.start(this, null) },
                )
            ),
            SettingsSection(
                s(R.string.clk_readout_what), listOf(
                    SettingsRow.Toggle(s(R.string.clk_ro_part_date), null, get = { prefs.readoutDate }, set = { prefs.readoutDate = it }),
                    SettingsRow.Toggle(s(R.string.clk_ro_part_weather), s(R.string.clk_ro_part_weather_info), get = { prefs.readoutWeather }, set = { prefs.readoutWeather = it }),
                    SettingsRow.Action(s(R.string.clk_weather_place), s(R.string.clk_weather_place_info), value = { prefs.weatherPlace.ifBlank { s(R.string.clk_weather_place_none) } },
                        visible = { prefs.readoutWeather }) { choosePlace() },
                    SettingsRow.Toggle(s(R.string.clk_ro_part_events), s(R.string.clk_ro_part_events_info), get = { prefs.readoutEvents }, set = { on ->
                        prefs.readoutEvents = on
                        if (on && !NextEvent.allowed(this)) {
                            calendarFor = "readout"
                            askCalendar.launch(android.Manifest.permission.READ_CALENDAR)
                        }
                    }),
                    SettingsRow.Toggle(s(R.string.clk_ro_part_todos), s(R.string.clk_ro_part_todos_info), get = { prefs.readoutTodos }, set = { prefs.readoutTodos = it }),
                    SettingsRow.Toggle(s(R.string.clk_ro_part_alarms), null, get = { prefs.readoutAlarms }, set = { prefs.readoutAlarms = it }),
                    SettingsRow.Toggle(s(R.string.clk_ro_part_quote), s(R.string.clk_ro_part_quote_info), get = { prefs.readoutQuote }, set = { prefs.readoutQuote = it }),
                )
            ),
            SettingsSection(
                s(R.string.clk_readout_voice_section), listOf(
                    SettingsRow.Action(s(R.string.clk_readout_name), s(R.string.clk_readout_name_info), value = { prefs.readoutName.ifBlank { s(R.string.clk_readout_name_auto) } }) {
                        org.plentysoftware.ui.PlentyDialogs.ask(this, s(R.string.clk_readout_name), s(R.string.clk_readout_name_hint), prefs.readoutName) { n ->
                            prefs.readoutName = n.trim().take(40)
                            screen.draw()
                        }
                    },
                    SettingsRow.Action(s(R.string.clk_readout_voice), s(R.string.clk_readout_voice_info), value = { prefs.readoutVoice.ifBlank { s(R.string.clk_readout_voice_best) } }) { chooseVoice() },
                    SettingsRow.Choice(
                        s(R.string.clk_readout_speed), null,
                        options = { listOf(80 to s(R.string.clk_speed_slow), 95 to s(R.string.clk_speed_normal), 110 to s(R.string.clk_speed_quick)) },
                        get = { prefs.readoutSpeed }, set = { prefs.readoutSpeed = it },
                    ),
                    SettingsRow.Action(s(R.string.clk_readout_more_voices), s(R.string.clk_readout_more_voices_info)) { a ->
                        open(a, Intent("com.android.settings.TTS_SETTINGS"))
                    },
                )
            ),
        )
    )

    /** The weather's place: found by name with Open-Meteo, or Plenty Weather's (when it shares its forecast). */
    private fun choosePlace() {
        org.plentysoftware.ui.PlentyDialogs.ask(this, s(R.string.clk_weather_place), s(R.string.clk_weather_place_hint), prefs.weatherPlace.substringBefore(',')) { q ->
            if (q.isBlank()) {
                prefs.weatherPlace = ""
                prefs.weatherLat = ""
                prefs.weatherLon = ""
                screen.draw()
                return@ask
            }
            org.fossify.commons.helpers.ensureBackgroundThread {
                val found = try { Readout.findPlaces(q) } catch (_: Exception) { null }
                runOnUiThread {
                    if (isDestroyed) return@runOnUiThread
                    when {
                        found == null -> toast(R.string.clk_weather_offline)
                        found.isEmpty() -> toast(R.string.clk_weather_not_found)
                        else -> org.plentysoftware.ui.PlentyDialogs.choose(this, s(R.string.clk_weather_place), null, found.map { (label, lat, lon) ->
                            org.plentysoftware.ui.PlentyChoice(label) {
                                prefs.weatherPlace = label
                                prefs.weatherLat = lat
                                prefs.weatherLon = lon
                                screen.draw()
                            }
                        })
                    }
                }
            }
        }
    }

    /** The voices on the phone for its language, offline and most natural first. */
    private fun chooseVoice() {
        var tts: android.speech.tts.TextToSpeech? = null
        tts = android.speech.tts.TextToSpeech(this) { status ->
            val t = tts ?: return@TextToSpeech
            val lang = java.util.Locale.getDefault().language
            val voices = if (status == android.speech.tts.TextToSpeech.SUCCESS) try {
                t.voices.orEmpty().filter { it.locale.language == lang && !it.features.contains(android.speech.tts.TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) }
                    .sortedWith(compareBy({ if (it.isNetworkConnectionRequired) 1 else 0 }, { -it.quality }, { it.name }))
            } catch (_: Exception) { emptyList() } else emptyList()
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                val choices = listOf(org.plentysoftware.ui.PlentyChoice(s(R.string.clk_readout_voice_best)) {
                    prefs.readoutVoice = ""
                    screen.draw()
                }) + voices.take(40).map { v ->
                    val quality = s(if (v.quality >= android.speech.tts.Voice.QUALITY_VERY_HIGH) R.string.clk_voice_natural else if (v.quality >= android.speech.tts.Voice.QUALITY_HIGH) R.string.clk_voice_good else R.string.clk_voice_basic)
                    org.plentysoftware.ui.PlentyChoice((if (v.name == prefs.readoutVoice) "✓ " else "") + v.name, quality + " · " + v.locale.displayCountry + if (v.isNetworkConnectionRequired) " · " + s(R.string.clk_voice_online) else "") {
                        prefs.readoutVoice = v.name
                        screen.draw()
                        try { startService(Intent(this, ReadoutService::class.java).putExtra("sample", true)) } catch (_: Exception) {}
                    }
                }
                org.plentysoftware.ui.PlentyDialogs.choose(this, s(R.string.clk_readout_voice), if (voices.isEmpty()) s(R.string.clk_voice_none) else s(R.string.clk_readout_voice_info), choices)
                t.shutdown()
            }
        }
    }

    private fun haSummary() = s(when (prefs.ha) {
        "server" -> R.string.clk_ha_via_server
        "direct" -> R.string.clk_ha_direct
        else -> R.string.clk_off
    })

    private fun homeAssistant() = SettingsPage(
        HA, s(R.string.clk_home_assistant), R.drawable.clk_ic_home, s(R.string.clk_ha_desc), listOf(
            SettingsSection(
                s(R.string.clk_ha_connection), listOf(
                    SettingsRow.Choice(
                        s(R.string.clk_ha_how), s(R.string.clk_ha_how_info),
                        options = { listOf("off" to s(R.string.clk_off), "server" to s(R.string.clk_ha_via_server), "direct" to s(R.string.clk_ha_direct)) },
                        get = { prefs.ha }, set = { prefs.ha = it; Alarms.schedule(this) },
                    ),
                    SettingsRow.Action(s(R.string.clk_ha_address), s(R.string.clk_ha_address_info), value = { prefs.haUrl.ifBlank { s(R.string.clk_none) } }, visible = { prefs.ha == "direct" }) {
                        org.plentysoftware.ui.PlentyDialogs.ask(this, s(R.string.clk_ha_address), "http://homeassistant.local:8123", prefs.haUrl) { v ->
                            prefs.haUrl = v.trim().trimEnd('/')
                            screen.draw()
                        }
                    },
                    SettingsRow.Action(s(R.string.clk_ha_token), s(R.string.clk_ha_token_info), value = { s(if (HomeAssistant.Token.get(this) != null) R.string.clk_ha_token_saved else R.string.clk_none) }, visible = { prefs.ha == "direct" }) {
                        org.plentysoftware.ui.PlentyDialogs.ask(this, s(R.string.clk_ha_token), s(R.string.clk_ha_token_hint), password = true) { v ->
                            try { HomeAssistant.Token.set(this, v) } catch (_: Exception) { toast(R.string.clk_ha_failed) }
                            screen.draw()
                        }
                    },
                    SettingsRow.Action(s(R.string.clk_ha_test), visible = { prefs.ha != "off" }, icon = R.drawable.clk_ic_home) {
                        toast(R.string.clk_ha_testing)
                        org.fossify.commons.helpers.ensureBackgroundThread {
                            val problem = HomeAssistant.test(this)
                            runOnUiThread { if (!isDestroyed) org.plentysoftware.ui.PlentyDialogs.show(this, s(R.string.clk_ha_test), problem ?: s(R.string.clk_ha_works), s(android.R.string.ok), {}) }
                        }
                    },
                )
            ),
            SettingsSection(
                s(R.string.clk_wake_lights), listOf(
                    SettingsRow.Action(s(R.string.clk_wake_lights_which), s(R.string.clk_wake_lights_which_info), value = { lightsSummary() }, visible = { prefs.ha != "off" }) { chooseLights() },
                    SettingsRow.Choice(
                        s(R.string.clk_wake_lights_start), null,
                        options = { listOf(5, 10, 15, 20, 30, 45, 60).map { it to getString(R.string.clk_min_before, it) } },
                        get = { prefs.haLead }, set = { prefs.haLead = it; Alarms.schedule(this) },
                        visible = { prefs.ha != "off" && prefs.haLights.isNotBlank() },
                    ),
                )
            ),
            SettingsSection(
                s(R.string.clk_ha_automations), listOf(
                    SettingsRow.Toggle(s(R.string.clk_ha_events), s(R.string.clk_ha_events_info), get = { prefs.haEvents }, set = { prefs.haEvents = it }, visible = { prefs.ha != "off" }),
                    SettingsRow.Note(s(R.string.clk_ha_note)),
                )
            ),
        )
    )

    private fun lightsSummary(): String {
        val n = prefs.haLights.split(',').count { it.isNotBlank() }
        return if (n == 0) s(R.string.clk_none) else resources.getQuantityString(R.plurals.clk_things, n, n)
    }

    private fun chooseLights() {
        toast(R.string.clk_ha_testing)
        org.fossify.commons.helpers.ensureBackgroundThread {
            val result = try { Result.success(HomeAssistant.entities(this)) } catch (e: Exception) { Result.failure(e) }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                val list = result.getOrNull()
                if (list == null) {
                    org.plentysoftware.ui.PlentyDialogs.show(this, s(R.string.clk_wake_lights), result.exceptionOrNull()?.message ?: s(R.string.clk_ha_failed), s(android.R.string.ok), {})
                    return@runOnUiThread
                }
                val chosen = prefs.haLights.split(',').map { it.trim() }.filter { it.isNotEmpty() }.toMutableSet()
                val names = list.map { it.name + "  (" + it.domain + ")" }.toTypedArray()
                val checked = list.map { it.id in chosen }.toBooleanArray()
                androidx.appcompat.app.AlertDialog.Builder(this).setTitle(s(R.string.clk_wake_lights_which))
                    .setMultiChoiceItems(names, checked) { _, i, on -> if (on) chosen.add(list[i].id) else chosen.remove(list[i].id) }
                    .setPositiveButton(R.string.clk_save) { _, _ ->
                        prefs.haLights = chosen.joinToString(",")
                        Alarms.schedule(this)
                        screen.draw()
                    }
                    .setNegativeButton(android.R.string.cancel, null)
                    .showPlenty(this)
            }
        }
    }

    private fun timers() = SettingsPage(
        TIMERS, s(R.string.clk_timer_and_stopwatch), R.drawable.clk_ic_timer, s(R.string.clk_timers_desc), listOf(
            SettingsSection(
                null, listOf(
                    SettingsRow.Action(s(R.string.clk_timer_sound), null, value = { prefs.timerSoundName.ifBlank { s(R.string.clk_phone_sound) } }, icon = R.drawable.clk_ic_volume) {
                        picking = "timer"
                        pick(RingtoneManager.TYPE_ALARM, prefs.timerSound)
                    },
                    SettingsRow.Toggle(s(R.string.clk_keep_screen_on), s(R.string.clk_keep_screen_on_info), get = { prefs.keepScreenOn }, set = { prefs.keepScreenOn = it }),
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

    private fun bedside() = SettingsPage(
        BEDSIDE, s(R.string.clk_bedside), R.drawable.clk_ic_moon, s(R.string.clk_bedside_desc), listOf(
            SettingsSection(
                s(R.string.clk_nightstand), listOf(
                    SettingsRow.Action(s(R.string.clk_nightstand_open), s(R.string.clk_nightstand_info), icon = R.drawable.clk_ic_moon) { a ->
                        open(a, Intent(a, NightstandActivity::class.java))
                    },
                    SettingsRow.Toggle(s(R.string.clk_night_red), s(R.string.clk_night_red_info), get = { prefs.nightRed }, set = { prefs.nightRed = it }),
                    SettingsRow.Choice(
                        s(R.string.clk_night_bright), null,
                        options = { listOf(5, 15, 30, 60, 100).map { it to "$it%" } },
                        get = { prefs.nightBright }, set = { prefs.nightBright = it },
                    ),
                    SettingsRow.Toggle(s(R.string.clk_night_seconds), null, get = { prefs.nightSeconds }, set = { prefs.nightSeconds = it }),
                    SettingsRow.Action(s(R.string.clk_screen_saver), s(R.string.clk_screen_saver_info)) { a ->
                        open(a, Intent(android.provider.Settings.ACTION_DREAM_SETTINGS))
                    },
                )
            ),
            SettingsSection(
                s(R.string.clk_widgets_and_tiles), listOf(SettingsRow.Note(s(R.string.clk_widgets_note))),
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
                    SettingsRow.Action(s(R.string.clk_version), value = { BuildConfig.VERSION_NAME + " (" + s(R.string.clk_testing) + ")" }) {},
                    SettingsRow.Action(s(R.string.clk_whats_new), value = { "v" + BuildConfig.VERSION_NAME }) { open(it, "$REPO/releases/tag/v${BuildConfig.VERSION_NAME}") },
                    SettingsRow.Action(s(R.string.clk_licence), value = { "GPL-3.0" }) { open(it, "$REPO/blob/main/LICENSE") },
                    SettingsRow.Action(s(R.string.clk_source), value = { REPO.removePrefix("https://") }) { open(it, REPO) },
                    SettingsRow.Action(s(R.string.clk_made_by), value = { "Plenty Software" }) { open(it, "https://apps.plentysoftware.org") },
                )
            ),
            SettingsSection(
                s(R.string.clk_credits), listOf(
                    SettingsRow.Note(s(R.string.clk_credits_text)),
                    SettingsRow.Action(s(R.string.clk_credit_open_meteo), value = { "CC BY 4.0" }) { open(it, "https://open-meteo.com") },
                )
            ),
            SettingsSection(s(R.string.clk_privacy_title), listOf(SettingsRow.Note(s(R.string.clk_privacy)))),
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
        const val RINGING = "ringing"
        const val WAKING = "waking"
        const val READOUT = "readout"
        const val TIMERS = "timers"
        const val WORLD = "world"
        const val BEDSIDE = "bedside"
        const val HA = "home_assistant"
        const val PERMISSIONS = "permissions"
        const val ABOUT = "about"
        private const val REPO = "https://github.com/plentysoftware/plenty-clock"
    }
}
