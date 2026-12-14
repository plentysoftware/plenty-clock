# Plenty Clock: status

## Version

Released: 0.20.4 (beta), Kotlin on plenty-apps 3c7eaa8. Next: 0.21.0, rewritten in Rust (below).

## The Rust rewrite (0.21.0, branch `rust`, family rebuild 14 Dec)

- Engine (`crates/clock`, 88 tests) and app logic (`crates/logic`, 27 tests through a fake phone) on Plenty Core 0.12.0 (`plenty-core` submodule, core-0120).
- **Phase 1 built** (`crates/app`, `android/`): tabs, first open, Alarms tab, editor with the sleep wheel, storing, ringing through the shell, Settings › Alarms and Ringing. World, Timer, Stopwatch, Nightstand, sync, backups, the takeover and the app's own ringing screen are phases 2 to 4.
- Pixel 9a (`.debug`): rang on the minute with the app closed and the screen off, over the lock screen; Snooze set it again 10 min on.
- **Phase 2 built** (14 Dec): World, Timer (with the interval timer), Stopwatch, the app's own ringing screen (Prove you're awake, sideways, big), Are you awake?, the upcoming notice, bedtime reminder, next calendar event, the morning read-out (speech, Plenty Weather's and Plenty To Do's shared lists, Open-Meteo), the nightstand and screen saver, both widgets, the tile's line, the shortcuts, Settings › Waking up, Morning read-out, Timer and stopwatch, World, Nightstand. Plenty Core branch `core-0120-clock2` (not merged). Sync, backups, the takeover, Share with someone and Home Assistant are phases 3 and 4.

## Decisions made for Declan

- 14 Dec (engine): Kotlin's words kept where the handover differs. Fastest/slowest from 3 laps. The 120 wake-up words as they are. Shakes 5–200 in Settings, at most 100 on the ringing screen. A missing 2:30 am rings an hour later; a doubled time rings the first time. Null resets a field. An alarm's snooze is kept to 0–60. Two read-out word fixes. Imports over 16 MB refused. Cities from jiff's database. The collection is `alarms`.
- 14 Dec (phase 1): the app logic is its own crate (`crates/logic`, in the root workspace) so its tests run on this computer, which can't build Slint's host tests (no fontconfig); CI also runs the app crate's.
- New ids are a plain UUID until the phone joins Plenty Connect, then the device prefix and a UUID (0.20.4 did the same; the sync adds the prefix on first send).
- Settings and Clock's own state (snoozes, the missed note, one-offs that rang while locked, groups off, colours last seen) live in device-protected storage; the look and App lock in the usual folder. A ring id is the alarm's id; a snooze's is `<id>#snooze`.
- "Stop ringing after" running out snoozes (0.20.4's words: "an alarm snoozes"), or stops when no snoozes are left. Get louder slowly: 5% to full in 57 s (0.20.4's steps).
- Plenty Music sounds ring the phone's alarm sound until Plenty Music can play through the shell. The plain ringing screen (Stop always stops) is used for every ring until the app's own ringing screen (phase 2).
- Bin off: a deleted alarm is marked gone past its 30 days (Plenty Connect still hears). The warning card's "alarm volume at 0" can't open Android's Sound page yet (the shell has none): Fix it says where to turn it up.
- Notifications › each kind's switch opens Android's page for that kind (only Android turns a channel off).
- `VERSION_CODE` 14 (APKs 141 to 143); the release key comes from the same `PLENTY_KEY_ALIAS` secret as 0.20.4 (`plenty-maps`).

- 14 Dec (phase 2): running timers ring through `alarm::plan` like alarms (so they also show as the status bar's next alarm, as Android shows every alarm clock); the interval timer's beeps through a new shell service (`beeps`); the upcoming notice, bedtime reminder, Are you awake? and the weather fetched early through new quiet wake-ups (`alarm::plan_due`). The read-out (after a stop, and Try it now) runs as a background job, as it may fetch the weather. Are you awake? shows full screen but makes no beep of its own (the shell has no one-off beep); with no answer it rings again a minute later, as 0.20.4. The stopwatch keeps wall-clock time (0.20.4 used time since start-up; a clock change moves it). World's list is the bundled database's cities under the continents and oceans (US/…, Brazil/… aliases left out). Widget style: Match the app keeps 0.20.4's rounded card; Light and Dark set a plain colour (square corners: RemoteViews can't tint the shape yet). Plenty Music: no door in Plenty Core yet, so a `plentymusic:` sound rings the phone's alarm sound (as phase 1). The phone's volume keys on the app's own ringing screen change the volume (only the shell's plain screen hands them to Clock): for the Plenty Core chat.

## Held (waiting for Declan's go)

- Nothing.

## Checked on the Pixel 9a (14 Dec, phase 2 `.debug`)

- Phase 1's missed checks: Show alarms opens the Alarms tab; holding cards, both ⋮ menus (fixed), New group, chips, Rename, Remove group, a group's switch; Settings › Alarms, Waking up, Timer and stopwatch, Privacy.
- World (add, Compare times, move, remove), Timer (a named timer rang in the background, the app's ringing screen, +1 min, Stop; saved timers; the interval timer's beeps to "All done"), Stopwatch (laps, fastest and slowest, saved time), a Quick nap with the app closed: the notification's Stop opened the ringing screen, the slide, a wrong word, the right word; Are you awake? asked a minute later and rang again with no answer; Snooze. Nightstand from ⋮ and from a place; shortcuts set (old `do` extra too); the tile added and removed; the next calendar event (calendar asked when turned on; revoked after); Try it now read aloud; Weather for found Townsville.

## Click-test first (needs Declan)

- A ring over the lock screen with the phone locked (the app's own screen when unlocked since the start; the plain one after a restart); placing both widgets and Widget style; the screen saver; a ringing alarm turned sideways; Big words and buttons.

## For the Plenty Core chat

- Branch `core-0120-clock2` (Clock's phase 2): quiet wake-ups, `Ring::stop_opens`, `notify::Notice`, `beeps`, `widget::refresh`/`set_tile`/`provider_of`, `WidgetView::zone`/`shown`, `family::read_shared`, `open_system("tts")`. Merge into core-0120 when happy.
- `PlentyMenu` calls `closed()` before `picked(i)`: an app that clears its menu number in `closed` can't tell which menu was picked (Clock's ⋮ menus did nothing in phase 1). Clock now keeps `menu-was`; consider calling `picked` first.
- Volume keys on an app's own ringing screen (`Ring::app_screen`); hiding the system bars (the nightstand); a one-off beep; a Plenty Music door (`plentymusic:` play and pause); a dialog's text box taking focus by itself.

- `files::open_system("sound")` (Android's Sound settings) for the warning card's alarm volume.
- `WarningCard` speaks "…Stop.. 1 more thing": its spoken label adds ". " after a line that already ends with one.

## For the Plenty Connect chat

- Nothing.
