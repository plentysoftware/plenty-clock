# Plenty Clock in Rust: the definition of done

Copied from `20261214 Plenty Clock design handover 1.0.0.md` §10. Tick each one off against the new app. A line is
ticked only when the whole of it works in the new app; what the engine (`crates/clock`) already does for a line is
noted under it as "Engine:".

## Screens

Phase 1 (14 Dec): the frame and four tabs, first open, Alarms, the editor, Settings (main page; Alarms, Ringing, Waking up, Timer and stopwatch, World, Nightstand, Notifications, Permissions; the rest say they're coming), the recycle bin.

Phase 2 (14 Dec): World, Timer, Stopwatch, the app's own ringing screen (once unlocked since the start; the shell's plain screen before), Prove you're awake, Are you awake?, the morning read-out, the nightstand, Settings › Morning read-out. Phase 3 (14 Dec): Use Plenty Connect?, Settings' Plenty Connect, Your data, Backups, Home Assistant. Phase 4 (14 Dec): Other ways to sync (Sync with another device: pairing, the paired phones, sister apps' pairings, Sync now, Unpair; Sync through a folder: the folder, its lock, Sync now, Stop) on Plenty Core's runner.

- Alarms (with groups, pinned items, the warning card) · Alarm editor (wake-up and standard) · Ringing (alarm and timer, big words, sideways) · the plain ringing screen before the first unlock · Prove you're awake (word and shake) · Are you awake? · Morning read-out (playing, with Stop reading)
- World (Compare times, add a city) · Timer (running, set, saved, interval timer) · Stopwatch (laps, saved times) · Nightstand
- First open · Use Plenty Connect?
- Settings and every page in §8 · Recycle bin

## Features (from the website listing, checked against the code)

- [x] Wake-up and standard alarms; the sleep wheel (green, yellow, red); bedtimes between sleep cycles; bedtime reminder
  - Engine: [x] both kinds in the record · [x] sleep zones, colours and words · [x] cycles (6, 5, 4 × 90 min + 15) · [x] 15 min less/more · [x] bedtime reminder time
  - App (phase 1): [x] both kinds in the editor · [x] the sleep wheel drawn in Slint (handles, arc in the zone colour, words, 15 min less/more, cycle chips) · [x] the bedtime reminder switch · [x] the reminder notification (phase 2, a quiet wake-up)
- [x] Repeat on chosen days or a set date; your own sound or Plenty Music wake-up music (Plenty Music: decided 14 Dec to wait until after 0.21.0; such an alarm rings the phone's alarm sound, said in the release note); get louder slowly; five vibration patterns; snooze length, limit, shorter each time
  - Engine: [x] days, once and set date · [x] sound checks (`content://`, `android.resource://`, `file:///system/media/…`, `plentymusic:`) · [x] the five vibration timings · [x] snooze length, limit, shorter each time, never under a minute
  - App (phase 1): [x] day circles and chips, set date (phase 4: the week starts where the phone's calendar says, Monday in Australia as 0.20.4; checked on the Pixel 9a) · [x] the phone's sounds and a file (the shell's picker) · [x] get louder slowly, the five patterns, snooze length, limit, shorter · [ ] Plenty Music: not in 0.21.0 (decided 14 Dec: after release; the phone's alarm sound rings, said in the release note)
- [x] Groups (turn a group on or off); Pause all alarms until a day; Skip public holidays (a phone calendar); Skip the next one (also from the upcoming notice)
  - Engine: [x] group off · [x] paused until a day · [x] holidays (given the calendar's days) · [x] skip the next one · [x] "Turn off this time"
  - App (phase 1): [x] group chips, labels with switches, New group, Rename, Remove · [x] Pause all alarms and Turn alarms back on · [x] Skip the next one / Don't skip · [x] holidays calendar chosen in Settings · [x] Turn off this time from the upcoming notice (phase 2)
- [x] Prove you're awake (type a word from the 120 plain words, or shake); slide to stop; Are you awake?
  - Engine: [x] the words, picking one, checking what's typed · [x] shakes needed
  - App (phase 2): [x] the ringing screen's slide and tap · [x] type a word · [x] shake (the shell's shake count) · [x] Are you awake? full screen, rings again with no answer, at most 3 times · [x] the notification's Stop opens the screen when it must be proved
- [x] Morning read-out: date, weather, calendar, to-dos, next alarm, thought for the day; your name, voice and speed
  - Engine: [x] every sentence, the 40 thoughts, weather codes in words
  - App (phase 2): [x] read through the shell's speech after a wake-up alarm is stopped (a background job) and Try it now · [x] Plenty Weather's and Plenty To Do's shared lists (`family::read_shared`), Open-Meteo once a place is chosen (https) · [x] the phone's calendars · [x] Weather for (Open-Meteo's search), your name, voice (read off the screen's thread), speed, Get more voices
- [x] Home Assistant: a scene as it rings, wake-up lights, `plenty_*` events; through Plenty Connect (admin-ticked entities only) or straight
  - Engine: [x] entity check · [x] wake-up lights list check · [x] early start time
  - App (phase 3): [x] the page (Off, Plenty Connect, Directly; address; token sealed in 0.20.4's place; Test the connection; lights; start; events) · [x] scene and events as background jobs, lights from a quiet wake-up, never waited on · [ ] checked against a real Home Assistant (none here to check against: for Declan's click-test)
- [x] Next alarm at the top; missed-alarm note and notification; next calendar event
  - Engine: [x] "Next alarm in 7 h 30 min · Tue 6:00 am" · [x] missed-alarm rule and words
  - App (phase 1): [x] the pinned next alarm · [x] the missed note (tap clears it) and the Missed alarm notification · [x] next calendar event (phase 2; calendar access asked when turned on; tap opens it)
- [x] Rings after a restart, before the first unlock
  - App (phase 1): [x] every change plans every ring through the shell and writes `alarms-locked.json` · [x] the hook works from the locked copy before the first unlock · [x] rang on the Pixel 9a with the app closed, screen off, over the lock screen; Snooze set it again · [x] a restart before unlock checked on the Pixel 9a (phase 4, 14 Dec: a one-off alarm set 4 min ahead, `adb reboot`; after the restart, still locked, the shell set it again from the locked copy; at the minute the ring service rang and the plain ringing screen showed over the lock screen; Stop stopped it, still locked) · [x] after the takeover, 0.20.4's alarms planned before the app opened (phase 3)
- [x] Timers: many at once, named, repeating, +1 min, saved timers (add, change, reorder), the interval timer
  - Engine: [x] running timers (0.20.4's list), pause, resume, +1 min, repeat, reset · [x] the typing pad · [x] interval phases, beeps and words
  - App (phase 2): [x] each running timer a planned ring (app closed too), "Timers counting down" notification · [x] +1 min, Keep going, Stop repeating when ringing · [x] saved timers as chips, Change, Move, Remove, + Add · [x] the interval timer with the shell's beeps
- [x] Stopwatch: laps with fastest and slowest, runs with the app closed, save with a name, share, .csv
  - Engine: [x] laps, splits, fastest and slowest (3 laps or more) · [x] saved times as words and .csv
  - App (phase 2): [x] kept in device storage with an ongoing notification · [x] Share, Save as a file, Rename, Delete
- [x] World clocks: ahead or behind, Compare times
  - Engine: [x] "Today · 1 h behind" · [x] Compare times · [x] the searchable list of cities (bundled time zone database)
  - App (phase 2): [x] your city with the small clock, Compare times, add, move, remove (to the bin) · [x] Share with someone (phase 3)
- [x] Nightstand (also the screen saver); two widgets; the tile; icon shortcuts (three fixed plus two saved timers)
  - App (phase 2): [x] red numbers, brightness, seconds, moving each minute, Back leaves · [x] `NightstandDream` opens it · [x] `ClockWidget` and `WorldWidget` (0.20.4's names) through the shell, Widget style · [x] the tile shows the next alarm · [x] `new_alarm`, `stopwatch`, `nightstand`, `timer_0`, `timer_1`
- [x] Plenty Connect: everything above, every 15 minutes or as chosen, and a few seconds after a change; Welcome back
  - Engine: [x] record shapes both ways, unknown fields kept, null clears · [x] settings snapshot and apply (phone-only and secrets kept out)
  - App (phase 3): [x] the page, Sync now, how often, Disconnect, Leave (keep or delete) · [x] join by QR or link · [x] Welcome back, Use Plenty Connect? · [x] background and soon after a change · [x] 0.20.4's settings record · [x] Clock's family door · [x] checked on the phone against a test server
- [x] Sync with another device; Sync through a folder; Share with someone (QR)
  - Engine: [x] Share with someone: 0.20.4's JSON both ways, never sound, group or scene; plain words
  - App (phase 3): [x] Share with someone from held alarms and cities (Send once QR, over Wi-Fi when too big, words), and taken in from Transfer's scan or a file · [x] Sync with another device and through a folder (phase 4, Plenty Core's `plenty_sync::phone::runner`: 0.20.4's pairs, folder and status carried over; the four switches honoured; rounds at the whole interval and 10 s after a change; checked on the Pixel 9a against a Kotlin Clock 0.20.4 phone made of the real Kotlin sync code, over the Wi-Fi both ways and through a locked folder both ways; pairing's six digits matched)
- [x] **Found in the code but not on the listing:** Quick nap (⋮), Make a copy, "+1 min" and "Keep going" on a ringing timer, Volume buttons, Turn the phone over, Shake to snooze, Big words and buttons, Try it now
  - Engine: [x] "+1 min" and "Keep going" (a repeating timer's next round) · [x] the settings for each
  - App (phase 1): [x] Quick nap · [x] Make a copy · [x] Volume buttons, Turn the phone over, Shake to snooze (the hook, by Settings; phase 4: also on the app's own ringing screen, and Change the volume steps the alarm volume; checked on the Pixel 9a) · [x] "+1 min" and "Keep going", Big words and buttons, Try it now (phase 2)
- [x] The shared data, look, privacy and tinker pieces (Standard §8 to §11)
  - Engine: [x] Clock's own export and import, both ways with 0.20.4 (test vectors) · [x] every setting key, default and range
  - App (phase 3): [x] Choose what to export and import (the four kinds and Plenty Connect details, locked), Transfer, What's stored, Reset all settings, Backups (folder and Plenty Connect), Export the bin · [x] the takeover of 0.20.4's data, checked on the phone · [x] Other ways to sync (phase 4)
- [x] **New:** the four "What this app sends" switches; the Stays on this phone note; the warning card
  - Engine: [x] the four switches and the filter every sync path uses · [x] the note, made from `phoneOnly` (a test checks they agree)
  - App (phase 3): [x] the switches honoured on send and receive (checked on the phone) · [x] the note on the page
  - App (phase 1): [x] the warning card, worst first, Fix it, checked again on return (phase 4: the alarm volume's Fix it opens Android's Sound settings)
  - App (phase 3): [x] the Home Assistant token hidden as it's typed (phase 4, checked on the Pixel 9a)

**Permissions:** internet, the Wi-Fi's multicast and state (finding your other phone, as 0.20.4), notifications, calendar (only when an extra needs it), boot completed, vibrate, exact alarms (`USE_EXACT_ALARM`, `SCHEDULE_EXACT_ALARM`), full-screen intent, foreground service (system exempted, media playback), the battery request, `SHARE_TODAY`, the camera only if Move or Send once scans a code. Nothing else.

**Notifications:** the seven kinds in §8.11, with today's channel ids.

## The engine (§13 step 3, §14 unit tests)

- [x] Record shapes for `alarm`, `timer`, `city`, `group`, `laps`, `settings` (0.20.4's fields and order)
- [x] Next-ring maths with `jiff` and its bundled time zone database: days, once, set date, skip next, paused, holidays, group off
- [x] Daylight saving both ways (Sydney April and October, London, New York), the 2:30 am gap, a time-zone change
- [x] Snooze: limit, shorter each time, never under a minute
- [x] Sleep zones and cycles
- [x] Settings accept and refuse (every range in §8)
- [x] Import and export both ways, against 0.20.4 files (`crates/clock/tests/vectors/`)
- [x] The Stays on this phone note matches `phoneOnly`
