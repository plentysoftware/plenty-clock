# Plenty Clock: status

## Version

Released: 0.20.4 (beta), Kotlin on plenty-apps 3c7eaa8. Next: 0.21.0, rewritten in Rust (below).

## The Rust rewrite (0.21.0, branch `rust`, family rebuild 14 Dec)

- Engine (`crates/clock`, 88 tests) and app logic (`crates/logic`, 27 tests through a fake phone) on Plenty Core 0.12.0 (`plenty-core` submodule, core-0120).
- **Phase 1 built** (`crates/app`, `android/`): tabs, first open, Alarms tab, editor with the sleep wheel, storing, ringing through the shell, Settings › Alarms and Ringing. World, Timer, Stopwatch, Nightstand, sync, backups, the takeover and the app's own ringing screen are phases 2 to 4.
- Pixel 9a (`.debug`): rang on the minute with the app closed and the screen off, over the lock screen; Snooze set it again 10 min on.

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

## Held (waiting for Declan's go)

- Nothing.

## Click-test first (the `.debug` build)

- An alarm two minutes ahead with the app closed; Snooze, then Stop. Holding cards and the ⋮ menus; a group's switch.

## For the Plenty Core chat

- `files::open_system("sound")` (Android's Sound settings) for the warning card's alarm volume.
- `WarningCard` speaks "…Stop.. 1 more thing": its spoken label adds ". " after a line that already ends with one.

## For the Plenty Connect chat

- Nothing.
