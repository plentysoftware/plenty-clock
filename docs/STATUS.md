# Plenty Clock: status

## Version

**0.21.0 (beta), released 15 Dec 2026** (`VERSION_CODE` 14, tag `v0.21.0` at f19e7d7): rewritten in Rust on Plenty Core 0.12.0 (released), `main` = `rust`. 0.20.4 (Kotlin) is the fallback release. Workflows cache Rust builds. Screens runs on the Rust app (since 17 Dec, c46a3a7); Household is still the Kotlin-era workflow.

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
