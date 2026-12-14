# Plenty Clock in Rust: the definition of done

Copied from `20261214 Plenty Clock design handover 1.0.0.md` §10. Tick each one off against the new app. A line is
ticked only when the whole of it works in the new app; what the engine (`crates/clock`) already does for a line is
noted under it as "Engine:".

## Screens

- Alarms (with groups, pinned items, the warning card) · Alarm editor (wake-up and standard) · Ringing (alarm and timer, big words, sideways) · the plain ringing screen before the first unlock · Prove you're awake (word and shake) · Are you awake? · Morning read-out (playing, with Stop reading)
- World (Compare times, add a city) · Timer (running, set, saved, interval timer) · Stopwatch (laps, saved times) · Nightstand
- First open · Use Plenty Connect?
- Settings and every page in §8 · Recycle bin

## Features (from the website listing, checked against the code)

- [ ] Wake-up and standard alarms; the sleep wheel (green, yellow, red); bedtimes between sleep cycles; bedtime reminder
  - Engine: [x] both kinds in the record · [x] sleep zones, colours and words · [x] cycles (6, 5, 4 × 90 min + 15) · [x] 15 min less/more · [x] bedtime reminder time
- [ ] Repeat on chosen days or a set date; your own sound or Plenty Music wake-up music; get louder slowly; five vibration patterns; snooze length, limit, shorter each time
  - Engine: [x] days, once and set date · [x] sound checks (`content://`, `android.resource://`, `file:///system/media/…`, `plentymusic:`) · [x] the five vibration timings · [x] snooze length, limit, shorter each time, never under a minute
- [ ] Groups (turn a group on or off); Pause all alarms until a day; Skip public holidays (a phone calendar); Skip the next one (also from the upcoming notice)
  - Engine: [x] group off · [x] paused until a day · [x] holidays (given the calendar's days) · [x] skip the next one · [x] "Turn off this time"
- [ ] Prove you're awake (type a word from the 120 plain words, or shake); slide to stop; Are you awake?
  - Engine: [x] the words, picking one, checking what's typed · [x] shakes needed
- [ ] Morning read-out: date, weather, calendar, to-dos, next alarm, thought for the day; your name, voice and speed
  - Engine: [x] every sentence, the 40 thoughts, weather codes in words
- [ ] Home Assistant: a scene as it rings, wake-up lights, `plenty_*` events; through Plenty Connect (admin-ticked entities only) or straight
  - Engine: [x] entity check · [x] wake-up lights list check · [x] early start time
- [ ] Next alarm at the top; missed-alarm note and notification; next calendar event
  - Engine: [x] "Next alarm in 7 h 30 min · Tue 6:00 am" · [x] missed-alarm rule and words
- [ ] Rings after a restart, before the first unlock
- [ ] Timers: many at once, named, repeating, +1 min, saved timers (add, change, reorder), the interval timer
  - Engine: [x] running timers (0.20.4's list), pause, resume, +1 min, repeat, reset · [x] the typing pad · [x] interval phases, beeps and words
- [ ] Stopwatch: laps with fastest and slowest, runs with the app closed, save with a name, share, .csv
  - Engine: [x] laps, splits, fastest and slowest (3 laps or more) · [x] saved times as words and .csv
- [ ] World clocks: ahead or behind, Compare times
  - Engine: [x] "Today · 1 h behind" · [x] Compare times · [x] the searchable list of cities (bundled time zone database)
- [ ] Nightstand (also the screen saver); two widgets; the tile; icon shortcuts (three fixed plus two saved timers)
- [ ] Plenty Connect: everything above, every 15 minutes or as chosen, and a few seconds after a change; Welcome back
  - Engine: [x] record shapes both ways, unknown fields kept, null clears · [x] settings snapshot and apply (phone-only and secrets kept out)
- [ ] Sync with another device; Sync through a folder; Share with someone (QR)
  - Engine: [x] Share with someone: 0.20.4's JSON both ways, never sound, group or scene; plain words
- [ ] **Found in the code but not on the listing:** Quick nap (⋮), Make a copy, "+1 min" and "Keep going" on a ringing timer, Volume buttons, Turn the phone over, Shake to snooze, Big words and buttons, Try it now
  - Engine: [x] "+1 min" and "Keep going" (a repeating timer's next round) · [x] the settings for each
- [ ] The shared data, look, privacy and tinker pieces (Standard §8 to §11)
  - Engine: [x] Clock's own export and import, both ways with 0.20.4 (test vectors) · [x] every setting key, default and range
- [ ] **New:** the four "What this app sends" switches; the Stays on this phone note; the warning card
  - Engine: [x] the four switches and the filter every sync path uses · [x] the note, made from `phoneOnly` (a test checks they agree)

**Permissions:** internet, notifications, calendar (only when an extra needs it), boot completed, vibrate, exact alarms (`USE_EXACT_ALARM`, `SCHEDULE_EXACT_ALARM`), full-screen intent, foreground service (system exempted, media playback), the battery request, `SHARE_TODAY`, the camera only if Move or Send once scans a code. Nothing else.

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
