# Plenty Clock: status

## Version

Released: 0.20.4 (beta), Kotlin. Ready, not released: **0.21.0** (`VERSION_CODE` 14), rewritten in Rust, branch `rust` (phases 1 to 4 built, 14 Dec). Release note, README and `docs/REWRITE.md` (all ticked or explained) are done. Plenty Core: branch `core-0120-clock4` (1c20ca1, from `core-0120-clock3`; not merged).

## What's in it

- Engine (`crates/clock`), app logic (`crates/logic`, tested on the computer through a fake phone), Slint app (`crates/app`), `android/` (manifest, stubs). Every screen and feature of 0.20.4; the takeover of 0.20.4's data inside `Clock::open`.
- Phase 4: Sync with another device and Sync through a folder on Core's new runner (`plenty_sync::phone::{runner, keep}`); the week starts where the phone's calendar says (Australia: Monday); the Home Assistant token hidden as it's typed; volume keys on the app's own ringing screen (the shell's `PlentyActivity`); the alarm volume's Fix it opens Android's Sound settings.

## Decisions made for Declan

- 14 Dec (engine, phases 1 to 3): Kotlin's words kept; ids a plain UUID until joined; settings and Clock's state in device storage; ring id = alarm id (`<id>#snooze`); "Stop ringing after" snoozes; louder 5% to full in 57 s; bin off marks deletes past 30 days; timers ring through `alarm::plan`; quiet wake-ups for the extras; stopwatch on wall-clock time; Clock's settings travel as 0.20.4's `settings` records in `alarms`; one "send alarms" off became all four off; a sync is 0.20.4's order; 0.20.4's files read, never changed; the HA token stays sealed where 0.20.4 kept it; `VERSION_CODE` 14, the release key from `PLENTY_KEY_ALIAS`.
- 14 Dec (phase 4): Plenty Music waits until after 0.21.0; a `plentymusic:` alarm rings the phone's alarm sound (said in the release note).
- Other ways to sync's state stays in 0.20.4's own place (`no_backup/plenty_sync`: `me`, `pairs`, `folderpw`, `folderkeys` sealed by the Keystore's `plenty_sync_keys`, `ledger.json`); its status settings (`plenty_connect_othersync.xml`) are taken over once into `status.json` there. Pairings and the folder carry over on update (not checked on the phone from a real 0.20.4 install).
- The four "What this app sends" switches also apply to Sync with another device and the folder (new: 0.20.4 sent everything that way). A kind that's off is neither sent nor taken, nor deleted on the other phone.
- A round runs at the next whole interval (Plenty Connect's, as 0.20.4) and 10 s after a change, only when what Clock would send changed (a hash kept in the store).
- Stop syncing through a folder doesn't give back Android's permission for the folder (it may be the backup folder too).
- The region table (made on a computer) gives Australia Sunday; the phone's calendar is asked instead, as 0.20.4 did (`plenty_shell::phone::first_day`). A Plenty Core change: `Ctx` gains `phone_first_day` (other apps add `phone_first_day: None` when they move to it).
- "Change the volume" steps the alarm volume with Android's volume bar (the plain ringing screen did nothing before).
- Checking phone sync with one phone: a "Kotlin Clock 0.20.4 phone" made of the real Kotlin sync code (Plenty Core's `tools/interop/kotlin-phone`, on this computer, same Wi-Fi), the code read from a screenshot (OpenCV in the scratchpad).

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

## For the Plenty Connect chat

- Nothing.
