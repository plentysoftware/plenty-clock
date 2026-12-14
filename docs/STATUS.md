# Plenty Clock: status

## Version

0.20.4 (beta), December 2026. Shared code: plenty-apps 3c7eaa8.

## What it does now

Wake-up and standard alarms, world clocks, timers, stopwatch, the morning read-out, and Home Assistant through Plenty Connect.

## In 0.20.1

- Every Clock setting reaches a new phone, vibration pattern included; sounds, holidays calendar and the Home Assistant address stay on this phone.
- Counters and one-time notes are out of settings files and sync.
- The server's reasons in plain words; Move over Wi-Fi works.

## The Rust rewrite (0.21.0, branch `rust`, family rebuild 14 Dec)

- Engine done (`crates/clock`, 94 tests, jiff with its bundled time zones): records, settings, next ring, snooze, sleep, words, timers, stopwatch, world, import/export, the four send kinds, share, read-out. Plenty Core's alarms, ringing and screen pieces next, then the app.

## Decisions made for Declan

- 14 Dec (engine): Kotlin's words kept where the handover differs ("That isn't a Plenty Clock file.", the .csv total row last). Fastest/slowest from 3 laps (the handover; Kotlin marked from 2). The 120 wake-up words kept as they are (one, "garden", is in twice). Shakes: Settings allow 5–200, the ringing screen asks at most 100, as Kotlin. A time that doesn't exist (2:30 am on the change) rings an hour later, as Java did; a time that happens twice rings the first time. A null field in a record goes back to its default. An alarm's own snooze is kept to 0–60 when read. Two read-out word fixes ("…12 degrees." with no summary; no double full stop). Imports over 16 MB are refused in plain words. The city list is jiff's database with Kotlin's filter. The collection is `alarms` (the Kotlin's, not `clock` as the card said).

## Held (waiting for Declan's go)

- Nothing.

## Known issues

- None known. See the latest screens report for checker noise.

## Click-test first

- Move to a new phone: alarms ring on the new phone before it's first unlocked.
- Morning read-out still reads today's forecast from Weather.

## For the Plenty Connect chat

- Nothing.
