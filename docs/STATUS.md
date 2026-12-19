# Plenty Clock: status

## 0.22.0 released (19 Dec 2026)

- **Released:** https://github.com/plentysoftware/plenty-clock/releases/tag/v0.22.0 (pre-release, beta), from `main` 18684fe, Release run 50434544134.
- **Signing:** all three APKs (arm64, armv7, x86_64) checked with `apksigner verify --print-certs`: SHA-256 `1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b`, the family key.
- **F-Droid:** plenty-fdroid repo.yml 50436263675 green; https://apps.plentysoftware.org/repo/index-v1.json lists 0.22.0.
- **Website:** plentysoftware.org deploy.yml 50438771366 green; plentysoftware.org/apps/clock/ shows 0.22.0.
- **Old releases:** 0.20.4 deleted; 0.21.0 kept as the fallback. Tags kept.

## Alignment round (18 Dec): 0.22.0 ready on `rust` (not released)

**0.22.0 ready:** on Plenty Core v0.33.0 (the submodule at the tag, b75dbcd), `VERSION_CODE` 15, release note `.github/release-note.md`. **All green on `rust` 061ff52 (19 Dec):** Build 50402673434, Screens 50402673391 (all six screens), Household 50402673675. 061ff52 adds `android/gradle.properties` (Gradle 4 GB): Clock had none, so with `-p android` packaging ran on Gradle's 512 MB default and failed now and then (Build 50379941143's first try, in packageDebug). 4175b8f before it was green too (Build 50379941143, Screens 50379941361, Household 50379941966).

- **Core 0.32.0 (from 0.12.0):** Transfer between devices' six buttons and What's stored through `Tapped::Move` (Clock already answered every one; they reach it again); Help, Plenty Software and the privacy policy through `Tapped::Open` (they did nothing); the privacy round's `Ctx` (`privacy: Default`, as every app so far: see "Left"); `export` (Clock's file has a password and the Plenty Connect details); About's version from the crate (it said 0.21.0 by hand); licence `GPL-3.0-only`; Slint from `plenty-core/tools/slint.sh` in Build, Release, Screens and `tools/build-rust.sh`, no `sed` on `Cargo.toml`. With the move come Core's fixes for rows with a second line doing nothing (Alarms' Stop ringing after and Sound), wrapped rows drawn over the next, About's Core version and Privacy last, tap to type, the gesture bar's inset and the screens walk that reaches Settings' end. `sync_restoring`: Clock already restores before every sync in its own order (restore, pull, settings, push: `crates/logic/src/sync.rs`), so it keeps that; `AppInfo` already sends `group` and `install`.
- **Household** checks the Rust app (it built the Kotlin `app/`): `android/`'s `:app:checkDebug` builds the Rust library first (`tools/build-rust.sh`, as To Do's), and it runs on `rust` too.
- **Screens** has 180 minutes per screen (a walk to Settings' end takes longer than 75) and its made-up content through `PLENTY_SCREENS_BEFORE`.
- **The phone check's dead Welcome (findings 1.2.0 §15, Build 49954881126) was not reproduced.** On an Android emulator at API 35 and API 36 (Android 16, as the Pixel), launched from the launcher with nothing granted and nothing answered, Start fresh worked every time: the released 0.21.0 APK, that exact debug APK, 0.21.0 installed over 0.20.4 (which then answered taps), and a relaunch after a force stop (branch `diag-first-open`, runs 50243150670 and 50243859414). The app's own code for Welcome is plain (`crates/app/src/lib.rs`, `on_fo_start`), and a release build aborts on a panic (the app would have closed, not stayed). What differs on the phone: arm64, the real GPU, and an older debug of the same package replaced first (a CI debug is signed with each run's own key, so it can't be installed over another run's: it must have been uninstalled, its data with it). Camera showed the same on the same afternoon; To Do and Calculator, built the same hour, didn't. **For the next phone round:** if Welcome is dead again, `adb shell dumpsys window | grep -E "mCurrentFocus|mFocusedApp"`, `adb shell dumpsys input | grep -A3 "FocusedWindow"` and `adb logcat -d` right after a tap, to see which window has the touch.

### Feature parity (0.22.0)

Against 0.20.4 (the Kotlin `main` before the rewrite, its README and screens) and everything agreed since (REWRITE.md's inventory, this STATUS, the family review answers, Standard 3.3.0). Each line is built in the Rust app unless it says otherwise.

- [x] Wake-up and standard alarms; the sleep wheel; bedtimes between sleep cycles; the bedtime reminder
- [x] Repeat on chosen days or a set date; your own sound; get louder slowly; five vibration patterns; snooze length, limit, shorter each time
- [ ] **Wake-up music from Plenty Music.** Not built: Clock's side needs two pieces of Plenty Core's shell (asking another app to pick and handing its answer back, and the ring service handing the ringing to Plenty Music with 0.20.4's 15-second fallback to the alarm sound). They're shared code, so they belong in Core (reported to the main session). Until then an alarm set to Plenty Music rings the alarm sound, and the release note says so.
- [x] Groups; Pause all alarms until a day; Skip public holidays; Skip the next one (also from the upcoming notice)
- [x] Prove you're awake (a word or shaking); slide to stop; Are you awake?
- [x] Morning read-out: date, weather, calendar, to-dos, next alarm, thought for the day; your name, voice and speed
- [x] Home Assistant: a scene as it rings, wake-up lights, `plenty_*` events; through Plenty Connect or straight (not tried against a real Home Assistant: none here)
- [x] Next alarm at the top; missed-alarm note and notification; next calendar event
- [x] Rings after a restart, before the first unlock (checked on the Pixel, 14 Dec)
- [x] Timers: many at once, named, repeating, +1 min, saved timers, the interval timer
- [x] Stopwatch: laps with fastest and slowest, runs with the app closed, save with a name, share, .csv
- [x] World clocks: ahead or behind, Compare times, add, move, remove, Share with someone
- [x] Nightstand (also the screen saver); two widgets and Widget style; the tile; icon shortcuts
- [x] Plenty Connect: everything above, on a schedule and soon after a change; Welcome back; Use Plenty Connect?
- [x] Sync with another device; Sync through a folder; Share with someone (QR)
- [x] Quick nap, Make a copy, +1 min and Keep going on a ringing timer, Volume buttons, Turn the phone over, Shake to snooze, Big words and buttons, Try it now
- [x] Your data (Choose what to export and import, Transfer between devices, What's stored, Reset), Backups (folder and Plenty Connect), the recycle bin in backups (17 Dec), Export the bin
- [x] The four "What this app sends" switches, the Stays on this phone note, the warning card
- [x] Settings, About, Help, Privacy and security, Make it yours, Accessibility, Language and region (Plenty Core 0.32.0)
- [ ] **The privacy round's pieces** (offline mode, a proxy, What this app sent, locking exports, Is this app genuine?): no app has turned them on yet (every app passes `privacy: Default`), and Clock's go-online parts (the read-out's weather, Home Assistant) would need `plenty_sync::outside` at start. A family-wide step: reported to the main session to decide once for every app.

### Left, and why

- Plenty Music wake-up music and the privacy round's pieces: above.
- The sizes check (`sizes.yml`, `tools/sizes.py`) still builds and rings the Kotlin `app/` through 0.20.4's debug hook, so `app/` stays. It runs on pushes to `main` only (not a `rust` check). Rewriting it for the Rust app means ringing through the app's own screens (a 5-second timer from the Timer tab), then `app/` can go: not done in this round.
- Click-tests from 14 Dec (widgets, the screen saver, sideways ringing, Big words, a real Home Assistant, two real phones, an update over 0.20.4 with pairings) wait for the main session's phone round.
- Core's own list from Clock (dialog text box focus, `PlentyMenu` closing before `picked`, `WarningCard`'s doubled full stop, `SendOnceDialog` with one button): reported to the main session.
- Joining: Clock's join code is left as it is until Core 0.33.0's one Join Plenty Connect flow.

## Version

**0.21.0 (beta), released 15 Dec 2026** (`VERSION_CODE` 14, tag `v0.21.0` at f19e7d7): rewritten in Rust on Plenty Core 0.12.0 (released), `main` = `rust`. 0.20.4 (Kotlin) is the fallback release. Workflows cache Rust builds. Screens runs on the Rust app (since 17 Dec, c46a3a7); Household too from 0.22.0.

- Engine (`crates/clock`), app logic (`crates/logic`, tested on the computer through a fake phone), Slint app (`crates/app`), `android/` (manifest, stubs). Every screen and feature of 0.20.4; the takeover of 0.20.4's data inside `Clock::open`.
- Phase 4: Sync with another device and Sync through a folder on Core's new runner (`plenty_sync::phone::{runner, keep}`); the week starts where the phone's calendar says (Australia: Monday); the Home Assistant token hidden as it's typed; volume keys on the app's own ringing screen (the shell's `PlentyActivity`); the alarm volume's Fix it opens Android's Sound settings.

## Decisions made for Declan

- 14 Dec (engine, phases 1 to 3): Kotlin's words kept; ids a plain UUID until joined; settings and Clock's state in device storage; ring id = alarm id (`<id>#snooze`); "Stop ringing after" snoozes; louder 5% to full in 57 s; bin off marks deletes past 30 days; timers ring through `alarm::plan`; quiet wake-ups for the extras; stopwatch on wall-clock time; Clock's settings travel as 0.20.4's `settings` records in `alarms`; one "send alarms" off became all four off; a sync is 0.20.4's order; 0.20.4's files read, never changed; the HA token stays sealed where 0.20.4 kept it; `VERSION_CODE` 14, the release key from `PLENTY_KEY_ALIAS`.
- 14 Dec (phase 4): Plenty Music waits until after 0.21.0; a `plentymusic:` alarm rings the phone's alarm sound (said in the release note).
- 18 Dec (alignment round): the README no longer says wake-up music from Plenty Music "is coming back soon" (and its FAQ no longer says yes): the app doesn't offer it, so nothing about it is shown until Clock's Plenty Music door is built. The website's and F-Droid's words still say "soon": for the listings batch.
- Other ways to sync's state stays in 0.20.4's own place (`no_backup/plenty_sync`: `me`, `pairs`, `folderpw`, `folderkeys` sealed by the Keystore's `plenty_sync_keys`, `ledger.json`); its status settings (`plenty_connect_othersync.xml`) are taken over once into `status.json` there. Pairings and the folder carry over on update (not checked on the phone from a real 0.20.4 install).
- The four "What this app sends" switches also apply to Sync with another device and the folder (new: 0.20.4 sent everything that way). A kind that's off is neither sent nor taken, nor deleted on the other phone.
- A round runs at the next whole interval (Plenty Connect's, as 0.20.4) and 10 s after a change, only when what Clock would send changed (a hash kept in the store).
- Stop syncing through a folder doesn't give back Android's permission for the folder (it may be the backup folder too).
- The region table (made on a computer) gives Australia Sunday; the phone's calendar is asked instead, as 0.20.4 did (`plenty_shell::phone::first_day`). A Plenty Core change: `Ctx` gains `phone_first_day` (other apps add `phone_first_day: None` when they move to it).
- "Change the volume" steps the alarm volume with Android's volume bar (the plain ringing screen did nothing before).
- Checking phone sync with one phone: a "Kotlin Clock 0.20.4 phone" made of the real Kotlin sync code (Plenty Core's `tools/interop/kotlin-phone`, on this computer, same Wi-Fi), the code read from a screenshot (OpenCV in the scratchpad).
- 17 Dec: the old Kotlin app/ stays on rust for now (Declan said to remove it; not yet): sizes.yml (tools/sizes.py) rings alarms and timers through 0.20.4's debug-only DebugCheck broadcast and opens its Kotlin screens by their Android activities (Main, ClockSettings, Ring, LockedRing); the Rust app has no such debug hook. The Rust app is one Android screen with none of these, so the check can't go through the same screens until it's rewritten for the Rust app; app/ goes then (and its model files with it), with the workflow moved to android/ as Budget's, Recipes' and To Do's were. Screens now checks the Rust app with Plenty Core's screens check on the six screens (it built the Kotlin app), as Calendar and Camera do; before the first start, tools/screens-before.sh has the made-up person allow screenshots (shared_prefs/Prefs.xml, taken over at the first start); until that's answered the app hides itself, so every picture was black (Price Tracker's find, 17 Dec); a broken step fails the check.
- 17 Dec, Declan ("all yes"): **every app's backup carries the bin.** The Export everything file (backups, Your data's export and Transfer between devices) has the bin in Clock's data file as an extra `bin` list (each thing with when it was deleted, only the kinds ticked) that 0.20.4 leaves out; bringing one in puts each back in Plenty Core's bin with its deletion time, skips one the store already has (live or binned), the same thing here and one that has waited 30 days, and a thing in this phone's bin is no longer brought back live from a file (`yours::tests::the_bin_goes_in_the_backup_and_comes_back_to_the_bin`). Also: Screens pictures keep showing the app already set up for first open; the privacy round's design calls are accepted as in Plenty Core's STATUS.

## Checked on the Pixel 9a (14 Dec, phase 4)

- Day circles start on Monday; the HA token box shows dots; volume keys on the app's own ringing screen: Snooze/Stop stopped a ring, Change the volume stepped it down and up while it rang.
- Pairing with the Kotlin Clock phone (both showed 667 706), a round over the Wi-Fi each way (a new alarm in, a change out, 10 s after it), Unpair told the other phone. A locked folder both ways (Rust wrote, Kotlin read and wrote, Rust took it; a change went back). Stop syncing took this phone's file out.
- Restart before unlock: rang over the lock screen, Stop stopped it, still locked. **The phone now needs Declan's PIN.**

## For Declan (click-test)

- Unlock the Pixel (PIN). Clock debug has a one-off 21:28 alarm (off) left from the restart check: delete it if you like.
- Sync with a real second phone running 0.20.4 or 0.21.0 (Android's service discovery between two phones wasn't checked; the laptop peer used the known port); a 0.20.4 install with pairings updated in place; widgets and Widget style; the screen saver; sideways ringing; Big words; a real Home Assistant.

## For the Plenty Core chat

- Merge `core-0120-clock2`, `-clock3` and `-clock4` into core-0120 when happy. clock4: `phone::{keep, runner}` (any app: Plenty To Do next), `nearby::Wifi`/`PlentyNsd`, `secret::KeystoreSealer`, `phone::first_day` + `Region::with_phone_first_day` + `Ctx::phone_first_day`, `PlentyActivity`, `notify::step_alarm_volume`, phone `Store::changed_of` defaults to the Kotlin's fields, the Kotlin phone's Clock modes.
- Still wanted: a Plenty Music door; a dialog's text box taking focus by itself (typing goes to the page's search box); `PlentyMenu` calling `closed()` before `picked(i)`; `WarningCard`'s spoken label can double a full stop; `SendOnceDialog` with one button (pairing shows Done and Cancel).

## For the Plenty Connect chat: nothing.
