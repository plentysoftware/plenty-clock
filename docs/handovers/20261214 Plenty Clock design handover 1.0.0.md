20261214 · Plenty Clock design handover · 1.0.0

# Plenty Clock: design handover for the Rust rewrite

**For:** Claude Code, building Plenty Clock again in Rust on Plenty Core. **From:** the Plenty Clock design chat, 14 December 2026. That chat read:
- the repo (`main` and `ci-results`, 0.20.4)
- the shared code (`plenty-apps`)
- Plenty Core (`plenty-ui`, the shell, STATUS, PLAN)
- the Standard 2.4.0, the app layout sheet 1.0.0 and the new-app starter 2.4.0
- "Plenty Core look changes" 1.2.0
- the Calculator design handover 1.0.0
- the app's card, and past Clock chats

**Replaces:** `20261212 Plenty Clock rewrite handover 1.1.0.md`; move that one to `9-Old/`.

Clock is the second app on Plenty Core and the first that syncs, rings alarms, sends notifications and works before the phone's first unlock. Its Settings › Plenty Connect and Your data pages set the pattern for every syncing app. Where this handover and `plenty-ui` or the shell disagree, fix Plenty Core first (Standard §17 rule 9), not the app.

## Contents

1. Read this first
2. Decisions Declan made (14 December 2026)
3. The app: what stays the same
4. Today's app against the Standard: every difference and its fix
5. The screens
6. The new features (in the rewrite release)
7. Alarms ring every time, on time: how each part protects it
8. Settings
9. Data: what's kept, what syncs, the takeover, import and export
10. Inventory: the definition of done
11. Crates and the shell
12. For Plenty Core and the Plenty Connect chat
13. Order of work
14. Checks
15. Still open
16. Pictures and where the files go

---

## 1. Read this first

- **Rules that never bend:**
  - No Claude credit anywhere: no `Co-Authored-By`, no `Claude-Session`, nothing in commits, PRs, notes, files or comments.
  - Commits as `Declan Plenty <support@plentysoftware.org>`.
  - Hold new ideas and bugs in `docs/STATUS.md` under Held until Declan says "go".
  - Plain Australian English, "people" never "users".
  - Every document for Declan is named `YYYYMMDD Title X.Y.Z`, with the same as its first line.
  - Exact copy-paste commands with real values.
- **Outline first.** Before writing code, give Declan the rewrite outline (Standard §17 rule 7): what you'll build, in what order, the crates, the Plenty Core work first, and how long. Wait for his go.
- **Our own code.** Today's Kotlin and the Fossify-based shared code are a guide to what the app does. Don't copy them or any other project's code. Some things are facts, not code, and are kept exactly: the sleep zones, the 120 wake-up words, the five vibration timings, the setting keys and the record shapes (§9).
- **Android first.** No iPhone work, designs or documents.
- **Click-testing** is Declan's, on his Pixel 9a. Run every code check yourself, fully.
- **Pictures:** the mock-ups are in `4-Apps/Clock/Designs/` (list in §16), drawn in true black from Plenty Core's own sizes, colours and icons. Where a screen has no picture, today's app is the design, as §5 describes. Today's screenshots are on `ci-results` in `screens/shots/` (not `screens-phone/`, as the old handover said); they show empty screens only.

## 2. Decisions Declan made (14 December 2026)

| Decision | Why |
|---|---|
| **Every feature goes into the rewrite release itself**, including the three new ones in §6 | Declan: "have all features in the rewrite". Like Calculator, it's an exception to Standard §19.6. Build and check everything today's app does first, then the new features, then release. The release note says both. |
| **"What this app sends" is four switches** instead of one (§6.1) | Each kind of thing can stay off the server. This sets the pattern for every syncing app. |
| **A "Stays on this phone" note** on the Plenty Connect page (§6.2) | Standard §8: say exactly what goes to the server, and what doesn't. Also a pattern for every syncing app. |
| **One warning card on the Alarms tab** when something would stop alarms ringing (§6.3) | Replaces today's separate notices. Protects "every time, on time". |
| **The design otherwise stays the same:** the same screens, layout, colours, icon, words and features; only what breaks the Standard changes (§4) | The rewrite handover's direction, 12 December 2026. |
| **The outline go covers the crates** in §11, once they're tested on the Pixel 9a | Standard §17 "Our own code". |
| Standing from earlier chats | Feature-packed but laid out well and easy for anyone. Permissions is its own section. Saved timers show once, and more can be added. The stopwatch's main button is centred. Wake-up and standard alarms are separate kinds. Prove you're awake uses plain everyday words of 10 letters or fewer, never maths, with shake as the other option. Stop is a slide and Snooze a tap. Home Assistant works through Plenty Connect or straight to Home Assistant. |

## 3. The app: what stays the same

- **Name:** Plenty Clock · home screen "Clock" · tile "Next alarm".
- **App ID:** `org.plentysoftware.clock` (debug `.debug`), the same release key (alias `plenty-maps`), so it updates in place.
- **Colours:** app #3B4A57 · accent #FFC23D. **Icon:** `Designs/Plenty Clock.svg`, unchanged (a cream alarm clock with a yellow rim on the app colour). Keep the themed one-colour icon.
- **Bottom bar:** Alarms / World / Timer / Stopwatch, with today's icons (converted by Plenty Core's `tools/icons/convert.py --from … clk_ic_`).
- **Version:** **0.21.0 (beta)** unless Declan says otherwise. `VERSION_CODE` must go up (one APK per processor, as Calculator does).
- **Plenty Connect:** the collection `clock`, as today. **Internet:** only Plenty Connect, Open-Meteo for the read-out's weather (https only, only once a place is chosen), and Home Assistant (plain http only on the person's own network).
- **Launcher:** opens for Android's "Show alarms" (`SHOW_ALARMS`), as today, so the status-bar alarm icon and other apps land on the Alarms tab.
- **Doors to other Plenty apps:**
  - Plenty Weather and Plenty To Do share today's forecast and what's due (signature permission `org.plentysoftware.permission.SHARE_TODAY`).
  - Plenty Music plays wake-up music (`plentymusic:` sounds).
  - Calendars are read through the phone's calendar store.

## 4. Today's app against the Standard: every difference and its fix

| # | Where | Today | The rewrite |
|---|---|---|---|
| 1 | Alarms top bar | The next alarm sits as a subtitle under "Alarms"; a sliders icon ("Options") | Title only. The next alarm becomes a **pinned item** on the plain background under the bar (layout sheet page 2, item 7). The sliders icon becomes **⋮**: Pause all alarms (or Turn alarms back on) · Quick nap · Nightstand · New group. |
| 2 | Groups | A row of chips with switches inside the list, plus "+ Group" | **Filter chips in the top bar:** All · each group by name, scrolling sideways when there are many. Under All, each group's alarms come under a small grey label with that group's **on/off switch** on the right ("Work week · On"), and alarms in no group come last under "Not in a group". New group moves to ⋮. Hold a chip: Rename · Remove group (its alarms stay, just not in a group). |
| 3 | Alarms tab notices | Separate "Allow notifications…" and "Allow… over your lock screen" notices | **One warning card** (§6.3). |
| 4 | Alarm editor | Delete is an ✕, which reads as "close" | The **bin** icon, behind the Plenty dialog (Delete alarm? · Delete / Cancel). A deleted alarm goes to the recycle bin with "Moved to the bin · Undo". |
| 5 | Timer tab | A round + **and** a filled Start: two main actions | **Start** is the one main action. The + goes: Set a timer is always on the tab, below what's running. |
| 6 | First open | Four steps: Welcome with "Let's start", a privacy page with "I agree, carry on", Bring in a backup, then Join with "Not now" filled | **One screen** (§5.7): icon, name, a two or three line promise, **Start fresh** (main), **Bring in a backup** and **Join Plenty Connect** (second), and "Read the full privacy policy". If another Plenty app on the phone is already connected: **Use Plenty Connect?** instead (§5.8). |
| 7 | Permissions on first open | Some asked for before the first alarm | Asked for **when the first alarm is saved**, with a plain reason each (§7). |
| 8 | Settings main page | A big title on the plain background; long header line | Top bar "Settings" with the search bar in it, then the header card: **Clock** · "Alarms, timers, world clocks, the nightstand and how Clock syncs". |
| 9 | Settings sub-pages | Top bar with only a back arrow; header card, then the search bar below it | The page's name and the search bar in the top bar; the header card under them (layout sheet page 5). |
| 10 | Settings icons | The Kotlin's (filled feedback, palette, globe for Format, spiky gear) | Plenty Core's: outline Send feedback, paintbrush for Make it yours, ruler for Format, the one-colour Plenty Connect logo, the six-tooth gear. Clock's own seven rows keep today's icons: alarm, bell, sun, timer, globe, moon, home. |
| 11 | Words | "Sync with your other phone", "Move to a new phone", "Bring in" | Plenty Core's: **Sync with another device**, **Transfer between devices**, **Take a copy** / **Bring in a copy**. |
| 12 | Make it yours | Widgets and shortcuts as a note under Nightstand ("Bedside and widgets") | **Widgets** at the top of Make it yours (§8.13): the two widgets, the tile, Widget style, and the shortcuts note. |
| 13 | Recycle bin | The shared Kotlin page | Plenty Core's sub-page style: **Bring it back** on each item, **Empty bin** in red at the bottom behind a dialog. |
| 14 | About | Fossify credited; Privacy not last | Version (tap to copy) · Made by Plenty Software · GPL-3.0 · Source code · What's new · Credits (Open-Meteo, CC BY 4.0; the alarm sounds; each crate) · **Privacy** last. No Fossify. |
| 15 | Notifications page | Upcoming alarm and Bedtime reminder sit with the app's own rows | **Settings › Notifications** holds them (§8.11), with each kind's switch. "Alarms and timers ringing" shows **Always on** and can't be turned off there. |

## 5. The screens

**The frame every screen shares:**
- The top bar is in the app colour, edge to edge, with curved bottom corners, behind the status bar.
- Rounded cards sit on the plain background.
- The bottom bar has the four tabs; the tab you're on has an accent pill.
- No light/dark toggle anywhere.
- Everything comes from `plenty-ui`; nothing is typed into the app (no hard-coded sizes or colours).

### 5.1 Alarms (`Designs/20261214 Plenty Clock Alarms.png`)

- **Top bar:** "Alarms" · ⋮ · cog. Chips: All · Work week · Night shift (§4 #2).
- **Pinned, on the plain background:**
  - "Next alarm in 7 h 30 min · Tue 6:00 am" (clk_next_alarm). "No alarms on" when none.
  - "Dentist · Tue 9:30 am" (only with Next calendar event on).
  - "All alarms paused until 2 January. Tap to turn them back on." while paused.
  - The missed-alarm note ("Work at 6:00 am didn't ring: the phone was off or restarting.") until it's seen.
- **Alarm card:**
  - The time big ("6:00" with a small "am" in the region's 12 or 24-hour clock).
  - A line with ☀ "Wake-up" for wake-up alarms and the label.
  - The days as M T W T F S S, lit in the accent when on. Once: "Once · Tue 15 Dec".
  - A status line in the accent when there is one: Rings…, Snoozed until…, Skipping the next one, Skips public holidays, Off with its group.
  - Its switch on the right.
  - An off alarm's time is grey.
- **Tap** opens the editor. **Hold** selects (top bar shows the count and Delete, ⋮: Make a copy · Move to a group · Share with someone · Skip the next one or Don't skip · Stop snoozing).
- **+** (accent, bottom right): New alarm. **Empty:** "No alarms yet" · "Tap + to set one."
- **Turning an alarm on** says "Rings in 7 h 30 min". Turning a group on or off says "Work week: alarms on/off".

### 5.2 Alarm editor (`Designs/20261214 Plenty Clock Alarm editor.png`)

- **Top bar:** back · "New alarm" or "Change alarm" · bin (only when changing).
- **Kind:** a two-way choice, Wake-up alarm / Standard alarm, with its line under it (today's words).
- **Time card:** the time big (tap: the time picker); "Rings in 7 h 30 min" in the accent.
- **Your sleep (wake-up only):** the sleep wheel.
  - A 12-hour face. The moon handle sets bedtime and the sun handle the alarm.
  - The arc shows the sleep: green #2E9E5B from 7 to 10 hours, yellow #E0A82E from 6 to 7 hours or over 10, red #D9534F under 6. These are today's colours: the arc passes 3:1, and each zone has its own words.
  - In the middle: "8 h 30 min" and "bed at 9:30 pm".
  - Under it: the zone's words with a coloured dot; "15 min less" and "15 min more" buttons.
  - "Wake up between sleep cycles: go to bed at", with three chips for 6, 5 and 4 cycles of 90 minutes plus 15 to fall asleep: "8:45 pm (9 h)" · "10:15 pm (7 h 30 min)" · "11:45 pm (6 h)".
  - The wheel is drawn by the app in Slint. Its spoken description is today's clk_sleep_wheel, and the buttons do everything the handles do.
- **Repeat:** seven day circles; chips Weekdays · Weekends · Every day · Once.
- **Details:** Label · Sound (the phone's sounds, your own file, or Plenty Music: Liked, Mix or a playlist) · Vibrate · Vibration pattern · Snooze for. Each "As in Settings (…)" unless changed.
- **Waking up:**
  - Bedtime reminder (wake-up only).
  - Prove you're awake.
  - Are you awake?
  - Morning read-out.
  - Wake-up lights (only once Home Assistant lights are set up).
  - Start a Home Assistant scene (once Home Assistant is set up or there's a server).
- **More:** Group · Skip public holidays (repeating alarms only; says which calendar, or "Choose a holidays calendar in Settings first") · On a set date.
- **Save** (full width, accent) at the foot. Leaving with changes asks once.

### 5.3 Ringing (`Designs/20261214 Plenty Clock Ringing.png`)

- The whole screen in the app colour, over the lock screen.
- **The words:** "Alarm" or "Timer", the time very big, the label, and the date.
- **At the bottom:**
  - **Snooze 10 min** (outlined, big). "No snoozes left" in its place once the limit is reached.
  - **Slide to stop** (a track with the accent knob; Stopping an alarm can be set to Tap instead).
- **A timer ringing:** "+1 min" (or "Keep going" for a repeating timer) and Stop (or "Stop repeating").
- **Prove you're awake, if set,** replaces the stop slider: type the word shown, or shake the phone the set number of times. Snooze stays easy.
- **Big words and buttons** makes everything larger.
- Sideways and on tablets: the words on the left, the buttons on the right. Clear of the status bar, gesture bar and camera cut-out.
- **Before the first unlock after a restart:** a plainer ringing screen in the colours last seen. It shows the title, Snooze if allowed, and Stop, which always stops (no challenge: the usual store can't be read yet).
- **Are you awake?** (`AwakeActivity`, no picture): "Are you awake?" · "Tap to show you're up, or Work rings again." · "Ringing again in 58 s" · **I'm awake**.

### 5.4 World (`Designs/20261214 Plenty Clock World.png`)

- **Top bar:** "World" · cog.
- **Your own city card** (if Show your own city is on): a small analogue clock, the time, the date, the city in the accent.
- **Compare times card:** "Slide to see any time here in every city." While sliding, each city shows the time then, and the card says "3 h from now · 1:30 pm here".
- **Your cities:** a card each: the name, "Today · 1 h behind" or "Yesterday · 18 h behind", and the time.
- **+** adds a city (a searchable list of cities and time zones). **Hold** a city: Move up/down · Share with someone · Remove.
- **Empty:** "Add cities with +, to see their time here."

### 5.5 Timer (`Designs/20261214 Plenty Clock Timer.png`)

- **Top bar:** "Timer" · cog.
- **Running · 2:** a card per timer: name, "of 7 min" (or "Repeats · of 4 h"), the time left big, a progress bar, and +1 min · Pause/Resume · Reset (tonal buttons).
- **Set a timer:** the display "00h 10m 00s"; keys 1 to 9, 00, 0, delete; Add a name · Repeat · Save; **Start** (the one main button).
- **Saved timers:** chips ("Eggs · 7 min") and "+ Add". Tap starts; hold to Change, Move or Remove. Line: "Tap one to start it. Hold it to change, move or remove it."
- **Interval timer** row: Work, Rest and Rounds (40 s, 20 s, 8 by default), with a beep at each change, a notification while running, and "All done. Well done!" at the end.
- Timers keep going with the app closed, each with a notification.

### 5.6 Stopwatch (`Designs/20261214 Plenty Clock Stopwatch.png`)

- **Top bar:** "Stopwatch" · cog.
- The time big; **Lap · Start/Pause (centred, accent, big) · Reset**.
- **Laps:** Lap n · split · total. The fastest is marked with a flag and "Fastest" in the accent; the slowest "Slowest" in grey (with 3 laps or more).
- **Save laps and time:** a name ("Morning run, swim, 5 km…"). **Saved times:** name, date, laps, total. Tap: Share (as words) · Save as a file (.csv: `lap,split,time`) · Rename · Delete.
- Keeps running with the app closed (a notification while it runs).

### 5.7 First open (one screen) (`Designs/20261214 Plenty Clock First open.png`)

- The icon, "Plenty Clock", and: "Your alarms, timers and world clocks stay on this phone, and on your own Plenty Connect server if you join one. Nothing goes to us: no ads, no account, no tracking."
- **Start fresh** (main) · **Bring in a backup** · **Join Plenty Connect** (with its logo) · "Read the full privacy policy" (opens the policy, stays on the screen).
- Then straight to Alarms. No questions: everything has a default.

### 5.8 Use Plenty Connect? (`Designs/20261214 Plenty Clock First open Use Plenty Connect.png`)

- Shown instead of 5.7 when another Plenty app on the phone is already joined.
- "Use Plenty Connect?" · "Plenty To Do is already connected to Plenty Family on this phone. Use it here too, and everything of yours comes straight down: no QR code, no backup file."
- A card: "Connecting as Declan" · what Clock syncs.
- **Yes, use Plenty Connect** · **No, set it up another way** (goes to 5.7).
- While it comes down: "Getting your things from Plenty Family…". Then, after a takeover or first sync, **alarms are set straight away**, before the screen closes.

### 5.9 Nightstand (`Designs/20261214 Plenty Clock Nightstand.png`)

- Full screen, black, dim, with no bars.
- The time very big, the date, and the next alarm ("Tue 6:00 am · in 7 h 18 min").
- Red numbers (on by default), Brightness (30%), Show seconds (off). It never burns in: the clock moves a little every minute.
- Back leaves ("Press Back to leave the nightstand" the first time).
- Also the phone's screen saver (Android's Screen saver setting).

### 5.10 Widgets, tile and shortcuts (shell, Kotlin layouts)

- **Clock and next alarm** widget; **World clock** widget ("Add cities on the World tab" when empty). Both follow Widget style (Match the app, Light, Dark).
- **Quick Settings tile** "Next alarm": shows it, opens the Alarms tab.
- **Icon shortcuts:**
  - Fixed: New alarm · Stopwatch · Nightstand.
  - Then the first two saved timers ("Eggs · 7:00"), which start that timer.
  - Keep the ids `new_alarm`, `stopwatch`, `nightstand`, `timer_0`, `timer_1` and the widget, tile and dream class names, so placed widgets, the tile and pinned shortcuts keep working (Plenty Core's `plenty_shell::widget` stubs).

## 6. The new features (in the rewrite release)

### 6.1 Four switches under "What this app sends" (`Designs/20261214 Plenty Clock Settings Plenty Connect.png`)
- **Alarms and groups** · **Timers, saved timers and saved times** · **World clocks** · **Clock's settings**. All on by default and on takeover.
- Off means that kind is neither sent nor taken from the server. What's already there stays until deleted on the server's web page.
- Phone-to-phone and folder sync follow the same four switches.
- Record kinds behind each: `alarm` and `group` · `timer` and `laps` · `city` · `settings` (§9).

### 6.2 "Stays on this phone" note (same picture)
- A note card under the switches: "Stays on this phone, never sent: alarm and timer sounds, the holidays calendar, the Home Assistant address and token, and anything ringing right now."
- It lists exactly the `phoneOnly` keys in §9, so a test checks the two agree.

### 6.3 The warning card on the Alarms tab (`Designs/20261214 Plenty Clock Alarms warning card.png`)
- Shows at the top of the Alarms tab, above the pinned items, **only while at least one alarm is on** and something would stop it ringing.
- What it checks, worst first:
  1. Notifications off for Clock (or the ringing kind turned off in Android).
  2. Exact alarms not allowed ("Alarms and reminders").
  3. Full-screen alarms not allowed.
  4. The alarm volume at 0.
  5. Battery saving set to restrict Clock.
- **The card:** a bell in an accent tile; "Alarms might not ring"; one plain line for the worst problem (for example "Clock can't show alarms over your lock screen. Allow it so they ring when the phone is locked."); "1 more thing to fix" when there are others; **Fix it**, which opens the right Android page or asks, then checks again on return.
- A 2dp accent border. The word and the icon carry the meaning, not the colour (Standard §5.2).
- It can't be dismissed while the problem is there; it goes away by itself once fixed.
- The same checks show on Settings › Permissions.

## 7. Alarms ring every time, on time: how each part protects it

| Part | How |
|---|---|
| **Saving an alarm** (editor, a switch, Quick nap, a group switch, an import, a sync, a takeover) | Every change sets the phone's alarm-clock alarm for the next ring at once (`setAlarmClock`, which Do Not Disturb lets through and which shows in the status bar), and rewrites the locked copy (below). A test checks every path does both. |
| **Permissions** | Asked for when the first alarm is saved, in this order: notifications, alarms and reminders (exact alarms), alarms over the lock screen. Each has a plain reason. If any is refused: the warning card (§6.3). `USE_EXACT_ALARM` stays in the manifest, as today. |
| **A restart** | On `LOCKED_BOOT_COMPLETED` and `BOOT_COMPLETED`, and on a time, time-zone or app update, every alarm is set again. A one-off alarm that rang while locked is turned off in the real list after unlock. |
| **Before the first unlock** | Clock's small settings files and a copy of just the alarms (`alarms-locked.json`) live in **device-protected storage**, so they can be read before the first unlock. The plainer ringing screen (§5.3) shows, in the colours last seen. Plenty Core needs a device-protected store for this (§12). |
| **Ringing** | A foreground service plays the sound on the **alarm audio stream**, at alarm volume, through Do Not Disturb. It holds a wake lock, shows the full-screen screen, and vibrates in the chosen pattern. If the chosen sound or Plenty Music can't play, the phone's alarm sound plays instead, so an alarm is never silent. Get louder slowly starts quiet but never at 0. |
| **A flat-ish battery** | The ringing service is exempt (`FOREGROUND_SERVICE_SYSTEM_EXEMPTED`, as today); the battery permission is offered on the Permissions page. No network is needed to ring: Home Assistant scenes and the read-out's weather are fetched before the alarm and are never waited on. |
| **Snooze and stop** | Snooze is an easy tap and Stop needs a slide, so a sleepy tap can't stop it. Stop ringing after (10 min) stops the sound, never the alarm's next ring. Are you awake? rings again with no answer in a minute. |
| **Missed alarms** | If an alarm's time passed while the phone was off, a "Missed alarm" notification and a pinned note on the Alarms tab say so. |
| **Ringing notification kind** | Always on in Settings › Notifications. If Android has it off, the warning card shows. |
| **Paused, skipped and holidays** | Always shown on the card's status line and in the pinned items, so nothing is silently off. |
| **The upcoming notice** | 2 h before, a quiet notice with "Turn off this time", so turning one ring off is deliberate. |

## 8. Settings

### 8.1 The main page (`Designs/20261214 Plenty Clock Settings main page.png`)

Built by `plenty-ui`'s shared main page, in the fixed order.
- **Top bar:** back arrow, "Settings", search bar "Search settings".
- **Header card:** the alarm icon in an accent tile, **Clock**, "Alarms, timers, world clocks, the nightstand and how Clock syncs".
- No words under rows; accent icons; › on every row.

1. **Plenty Connect · Other ways to sync**
2. **Your data · Backups · Recycle bin**
3. **Clock** (label): **Alarms · Ringing · Waking up · Timer and stopwatch · World · Nightstand · Home Assistant**
4. **Notifications**
5. **Permissions**
6. **Look and feel** (label): **Make it yours · Accessibility · Language and region · Format**
7. **Privacy and security**
8. ~~Advanced~~: none
9. **Help and About** (label): **Help · Send feedback · About**

### 8.2 to 8.10: Clock's own pages

Each page has a header card with its icon, name and today's line. Values are in the accent, and every row keeps today's ⓘ words. **Key** is today's setting key: keep each one exactly (§9).

**8.2 Alarms** (`…Settings Alarms.png`). Line: "How alarms sound and vibrate, snoozing, public holidays and pausing."

| Section | Row | Values · default | Key |
|---|---|---|---|
| When it rings | Sound | the phone's alarm sound / a sound / Plenty Music · **The phone's alarm sound** | `alarm_sound`, `alarm_sound_name` (this phone) |
| | Get louder slowly | switch · **on** | `louder` |
| | Vibration pattern | Pulse, Heartbeat, Long, Rapid, Rising · **Pulse** | `vibration` |
| | Stop ringing after | 0 (never) to 60 min · **10 min** | `silence_after` |
| Snooze | Snooze for | 1 to 60 min · **10 min** | `snooze` |
| | Snooze limit | No limit, 1 to 10 · **No limit** | `snooze_limit` (0 = no limit) |
| | Shorter each time | switch · **off** | `snooze_shorter` |
| Skipping days | Holidays calendar | a phone calendar · **None** | `holidays_calendar`, `holidays_name` (this phone) |
| | Paused | Not paused / until a date | `paused_until` |
| On the Alarms tab | Next calendar event | switch · **off** (asks for calendar access when turned on) | `next_event` |

**8.3 Ringing.** Line: "The ringing screen, and snoozing or stopping without looking."

| Section | Row | Values · default | Key |
|---|---|---|---|
| The ringing screen | Stopping an alarm | Slide to stop / Tap · **Slide** | `stop_by` (`swipe`/`tap`) |
| | Big words and buttons | switch · **off** | `big_ringing` |
| Without looking | Volume buttons | Snooze / Stop / Change the volume · **Snooze** | `volume_buttons` |
| | Turn the phone over | Off / Snooze / Stop · **Off** | `flip` |
| | Shake to snooze | Off / On · **Off** | `shake` (`off`/`snooze`) |

**8.4 Waking up.** Line: "Proving you're awake, checking you stayed up, and the morning read-out."

| Section | Row | Values · default | Key |
|---|---|---|---|
| Prove you're awake | Prove you're awake | Off / Type a word / Shake the phone · **Off** | `challenge` |
| | Shakes needed | 5 to 200 · **30** (only with Shake) | `shakes` |
| After you stop it | Are you awake? | switch · **off** | `awake_check` |
| | Ask after | 1 to 30 min · **3 min** | `awake_minutes` |
| | Morning read-out | opens 8.5 · value On/Off | `readout` |

**8.5 Morning read-out** (a page under Waking up)

| Section | Row | Values · default | Key |
|---|---|---|---|
| Morning read-out | For wake-up alarms | switch · **off** | `readout` |
| | Try it now | reads it now | — |
| What it reads | The time and date | **on** | `readout_date` |
| | Today's weather | **on** (from Plenty Weather if it shares, else Open-Meteo) | `readout_weather` |
| | Weather for | a place by name · **Not set** | `weather_place`, `weather_lat`, `weather_lon` |
| | Today's calendar | **on** | `readout_events` |
| | To-dos due today | **on** (from Plenty To Do) | `readout_todos` |
| | Your next alarm | **on** | `readout_alarms` |
| | A thought for the day | **off** | `readout_quote` |
| The voice | Your name | up to 40 letters · **none** | `readout_name` |
| | Voice | the phone's voices · **the most natural one** | `readout_voice` |
| | Speed | 50 to 200% · **95%** | `readout_speed` |
| | Get more voices | opens Android's text-to-speech settings | — |

**8.6 Timer and stopwatch.** Line: "The timer sound, and keeping the screen on."
- Timer sound (this phone; `timer_sound`, `timer_sound_name`; never Plenty Music)
- Keep the screen on (**off**, `keep_screen_on`)
- Today's note about timers keeping going and what syncs

**8.7 World.** Line: "Your own city and the clocks for other places."
- Show your own city (**on**, `home_city`)

**8.8 Nightstand.** Line: "A big, dim clock for the bedside, which is also the phone's screen saver."
- Open nightstand
- Red numbers (**on**, `night_red`)
- Brightness (1 to 100%, **30%**, `night_bright`)
- Show seconds (**off**, `night_seconds`)
- Screen saver (opens Android's)

**8.9 Home Assistant.** Line: "Scenes when alarms ring, lights that come on slowly before you wake, and alarm events for your own automations."

| Section | Row | Values · default | Key |
|---|---|---|---|
| Connection | Connect through | Off / Plenty Connect / Straight to Home Assistant · **Off** | `ha` |
| | Address | (Straight only) http on your own network, else https | `ha_address` (this phone) |
| | Access token | (Straight only) sealed in the Keystore, never in settings or sent | — |
| | Test the connection | says what happened in plain words | — |
| Scenes when alarms ring | (note: chosen per alarm in the editor; through Plenty Connect, only the entities an admin ticked) | | |
| Wake-up lights | Lights and scenes | up to 20 `light.`/`scene.`/`script.`/`switch.` entities | `ha_lights` |
| | Start | 1 to 120 min before · **15 min** | `ha_lead` |
| Your own automations | Send alarm events | switch · **on** (`plenty_*` events only) | `ha_events` |

**8.10 Clock's other settings** (no row of their own):
- `tab` (this phone)
- `seconds` (off)
- `interval_work` 40, `interval_rest` 20, `interval_rounds` 8
- `bedtime_lead` 30 and `upcoming` 120 (on Notifications, 8.11)

### 8.11 Notifications (`…Settings Notifications.png`)
Header: "Notifications" · "What this app tells you about, and how."
- **Before an alarm:**
  - Upcoming alarm (0 = off, up to 1,440 min · **2 h before** · `upcoming`).
  - Bedtime reminder (0 to 120 min · **30 min before** · `bedtime_lead`).
- **What Clock tells you about:**
  - **Alarms and timers ringing: Always on** (ⓘ: "Alarms ring through this, so it can't be turned off here.")
  - Then switches, all **on**: Timers counting down · Upcoming alarms · Bedtime reminders · Missed alarms · Interval timer · Morning read-out.
- **Android:** Notification settings.
- These are Android's notification channels: keep today's channel ids, so a person's Android choices carry across.

### 8.12 Permissions (`…Settings Permissions.png`)
Header: "Permissions" · "What this app is allowed to use, and what for. The first ones make sure alarms always ring."
- **So alarms always ring:**
  - Notifications ("Alarms and timers ring through a notification").
  - Alarms over the lock screen ("So a ringing alarm fills the screen").
  - Alarms and reminders ("So alarms ring on the minute").
  - Battery ("So battery saving never holds an alarm back").
  - Each shows Allowed or Not allowed; tap to ask or open Android's page.
- **For the extras:** Calendar ("The next event, skipping holidays and the read-out").
- **Note:** "Clock never asks for your location, contacts, microphone or files."
- **Android:** App permissions.

### 8.13 The shared pages, as they apply here
- **Plenty Connect** (`…Settings Plenty Connect.png`), Plenty Core's page:
  - The status card ("Connected" · "Plenty Family · as Declan" · "This phone: Pixel 9a" · "Last sync: 2 min ago").
  - Sync now · Sync in the background (Every 15 minutes).
  - Encrypted link · Local (at home) · Public (away from home).
  - **What this app sends** (§6.1) · the **Stays on this phone** note (§6.2).
  - Disconnect this app · Leave the server, in red, each behind its dialog.
  - Not joined: the join note, Scan the QR code, Paste a join link, and Welcome back when another app is joined.
- **Other ways to sync:** Sync with another device (phone to phone) and Sync through a folder, Plenty Core's. Clock opts in with the four kinds.
- **Your data** (`…Settings Your data.png`):
  - Choose what to export, with tick boxes: Alarms and groups · Timers, saved timers and saved times · World clocks · Settings · Plenty Connect details (locked with a password).
  - Choose what to import · Transfer between devices.
  - On this phone: What's stored · Reset all settings (red; leaves alarms, timers and cities alone, and sets every alarm again afterwards).
- **Backups:** Plenty Core's: daily or weekly to a folder, locked, the newest 8, plus the optional locked copy on Plenty Connect.
- **Recycle bin:** deleted alarms, groups, saved timers, saved times and cities, each brought back whole, for 30 days. Bin kind `clock`.
- **Make it yours** (`…Settings Make it yours.png`):
  - **Widgets** at the top: Clock and next alarm · World clock · Next alarm tile (each "Add it…") · Widget style, and the shortcuts note.
  - Then Theme (True black) · App colour · Accent · Same colours in every Plenty app.
  - Layout: Style · Corners · Spacing · Names under the tabs (all kept).
- **Privacy and security:** App lock · Hide from screenshots · **Going online:** what Clock contacts (Open-Meteo only with a place chosen; Home Assistant only when set up) · Our promise (today's clk_privacy words).
- **Language and region / Format:** shared. 12 or 24-hour clock, first day of the week (the day circles start on it) and dates all come from here.
- **Help:** the repo's `#help`. **Send feedback:** shared. **About:** §4 #14.

## 9. Data: what's kept, what syncs, the takeover, import and export

**What today's app keeps.** The takeover reads these once, checks them, and moves them into Plenty Core's store. Then it **sets every alarm before first open finishes**.

| Where | Holds | Kept? |
|---|---|---|
| `files/clock.json` | Every item, each with `id`, `rev`, `dirty`, `deleted` and its data. **Kinds:** `alarm`, `timer` (saved timer), `city`, `group`, `laps` (saved time), `settings` (the Plenty Connect settings copy) | Yes, all of it, with ids unchanged (they start with the device prefix) and dirty items still waiting to send |
| Device storage `plenty_clock` | The settings in §8 (keys as listed, defaults as given) | Yes |
| Device storage `plenty_clock_timers`, `_stopwatch`, `_intervals`, `_snooze`, `_set`, `_awake`, `_reminders` | Running timers, a running stopwatch, a running interval timer, snoozes, when each alarm is set for, Are you awake? waiting, reminders sent | Yes, this phone's own: a timer running through the update keeps running, and a snooze still rings |
| Device storage `alarms-locked.json` and its state (`rang_off`) | The locked copy of the alarms; one-offs that rang while locked | Yes; rebuilt from the alarms after takeover |
| `plenty_clock_ha` + the Keystore | Home Assistant mode details; the token sealed by a Keystore key | The token must come across unsealed and resealed by Plenty Core's secret store, or stay readable with the same key. Never in a file or a settings copy |
| `plenty_clock_weather` | The read-out's last fetched weather | No: fetched again |
| `plenty_clock_sync` | Plenty Connect pull state and the settings record's id | Plenty Core's own takeover of the Connect state |
| Shared bin entries | kind `clock` | Plenty Core's bin takeover; keep the kind |

**Record shapes** (the server keeps them as they are; Standard §19.2):
- **alarm:** `kind`, `hour`, `minute`, `days` (1 Monday to 7 Sunday; none = once), `label` (≤100), `on`, `sound`, `soundName`, `vibrate`, `snooze` (0 = Settings), `setAt`, `skipUntil`, `type` (`wake`/`standard`), `sleepMinutes` (480), `bedtime`, `date` (YYYY-MM-DD or ""), `group`, `challenge`/`awake`/`readout` (`default` or a value), `holidays`, `lights`, `pattern`, `scene`, `sceneName`.
- **timer:** `label`, `seconds`, `order`, `repeat`, `sound`, `soundName`.
- **city:** `zone` (IANA), `name`, `order`.
- **group:** `name`, `on`, `order`.
- **laps:** `name`, `total`, `laps[]` (ms).
- **settings:** `values`, `changed`.

Keep fields you don't understand; null clears. Sounds are `content://`, `android.resource://`, `file:///system/media/…` or `plentymusic:…`, and anything else becomes the default. Home Assistant entities match `^(light|scene|script|switch)\.[a-z0-9_]{1,200}$`.

**What syncs:** all of the above except this phone's own settings: `tab`, `ha_address`, `alarm_sound`, `alarm_sound_name`, `timer_sound`, `timer_sound_name`, `holidays_calendar`, `holidays_name`. Never synced: running state, snoozes, the token. An alarm's own `sound` travels with it, but if the other phone can't play it, it rings that phone's default.

**Import and export:**
- **Clock's own file stays readable both ways:** `plenty-clock-YYYY-MM-DD-HHmm.json`, `{"items":[…], "settings":{…}}`.
  - Import refuses anything without `items` ("That isn't a Plenty Clock backup").
  - It checks every item and setting (the ranges in §8).
  - It says "Added 12 alarms, timers and cities".
  - Files from 0.20.4 must import into the new app, and new files into 0.20.4.
- **Share with someone:** an alarm or a city as a Send once QR code (or over Wi-Fi if it's too big, or as plain words in the share sheet). Never its sound, group or scene. Today's JSON shape stays, so old and new phones can share both ways.
- **Saved times:** share as words, or save as .csv (`lap,split,time`, total first).

## 10. Inventory: the definition of done

Copy this into `docs/REWRITE.md` and tick each one off against the new app.

**Screens:**
- Alarms (with groups, pinned items, the warning card) · Alarm editor (wake-up and standard) · Ringing (alarm and timer, big words, sideways) · the plain ringing screen before the first unlock · Prove you're awake (word and shake) · Are you awake? · Morning read-out (playing, with Stop reading)
- World (Compare times, add a city) · Timer (running, set, saved, interval timer) · Stopwatch (laps, saved times) · Nightstand
- First open · Use Plenty Connect?
- Settings and every page in §8 · Recycle bin

**Features (from the website listing, checked against the code):**
- [ ] Wake-up and standard alarms; the sleep wheel (green, yellow, red); bedtimes between sleep cycles; bedtime reminder
- [ ] Repeat on chosen days or a set date; your own sound or Plenty Music wake-up music; get louder slowly; five vibration patterns; snooze length, limit, shorter each time
- [ ] Groups (turn a group on or off); Pause all alarms until a day; Skip public holidays (a phone calendar); Skip the next one (also from the upcoming notice)
- [ ] Prove you're awake (type a word from the 120 plain words, or shake); slide to stop; Are you awake?
- [ ] Morning read-out: date, weather, calendar, to-dos, next alarm, thought for the day; your name, voice and speed
- [ ] Home Assistant: a scene as it rings, wake-up lights, `plenty_*` events; through Plenty Connect (admin-ticked entities only) or straight
- [ ] Next alarm at the top; missed-alarm note and notification; next calendar event
- [ ] Rings after a restart, before the first unlock
- [ ] Timers: many at once, named, repeating, +1 min, saved timers (add, change, reorder), the interval timer
- [ ] Stopwatch: laps with fastest and slowest, runs with the app closed, save with a name, share, .csv
- [ ] World clocks: ahead or behind, Compare times
- [ ] Nightstand (also the screen saver); two widgets; the tile; icon shortcuts (three fixed plus two saved timers)
- [ ] Plenty Connect: everything above, every 15 minutes or as chosen, and a few seconds after a change; Welcome back
- [ ] Sync with another device; Sync through a folder; Share with someone (QR)
- [ ] **Found in the code but not on the listing:** Quick nap (⋮), Make a copy, "+1 min" and "Keep going" on a ringing timer, Volume buttons, Turn the phone over, Shake to snooze, Big words and buttons, Try it now
- [ ] The shared data, look, privacy and tinker pieces (Standard §8 to §11)
- [ ] **New:** the four "What this app sends" switches; the Stays on this phone note; the warning card

**Permissions:** internet, notifications, calendar (only when an extra needs it), boot completed, vibrate, exact alarms (`USE_EXACT_ALARM`, `SCHEDULE_EXACT_ALARM`), full-screen intent, foreground service (system exempted, media playback), the battery request, `SHARE_TODAY`, the camera only if Move or Send once scans a code. Nothing else.

**Notifications:** the seven kinds in §8.11, with today's channel ids.

## 11. Crates and the shell

| Job | Crate or piece | Licence | Notes |
|---|---|---|---|
| Time zones, world clocks, "next ring" maths across daylight saving | `jiff` with its bundled time zone database | MIT or Unlicense | Android's own zone files aren't in the standard layout, so bundle the database and refresh it with each release. Test vectors: alarms across the April and October changes (Sydney, London, New York), 2:30 am on the day it doesn't exist, a one-off in another zone. Pure Rust. |
| Weather for the read-out | Plenty Core's network piece (`ureq` + `rustls`) | MIT or Apache-2.0 | One https GET to Open-Meteo, small size cap. |
| JSON | `serde`, `serde_json` | MIT or Apache-2.0 | Already in Plenty Core. |
| Sleep zones, cycles, the words, quotes, snooze maths, vibration timings | our own code | — | Facts kept exactly (§1). |
| Exact alarms, boot, ringing service, full-screen screen, alarm sound and vibration, sensors, text-to-speech, sound picker, calendar reading, screen saver | **the shell** (Kotlin, through Plenty Core's one bridge) | — | None exist yet: §12. No crate replaces these: they are the phone's system services (Standard §17 "The shell"). |

## 12. For Plenty Core and the Plenty Connect chat

**Plenty Core first (Standard §17 rule 9), each with tests, in a Plenty Core release before Clock's screens.** Most of this is new to the shell, and Clock is its first real test (PLAN: "the first real test of the shell").

1. **Alarms bridge:**
   - Set and cancel exact alarm-clock alarms with a show intent (`setAlarmClock`).
   - Know whether exact alarms are allowed.
   - Reset everything on `LOCKED_BOOT_COMPLETED`, `BOOT_COMPLETED`, time or time-zone change, and app update.
   - Hand each firing straight to Rust.
2. **Device-protected storage:** a small Plenty Core store (or file area) that can be read before the first unlock, plus a way to tell whether the phone has been unlocked since it started. Clock's settings and the locked alarm copy live there.
3. **Ringing:**
   - A foreground service (system exempted, media playback) that plays a sound on the **alarm stream** through Do Not Disturb, with a fade-in.
   - Falls back to the default alarm sound if a sound can't play.
   - Vibrates a repeating waveform; holds a wake lock.
   - A full-screen-intent activity over the lock screen, and knows whether full-screen is allowed.
   - Volume-key, flip and shake events to Rust.
4. **A `plenty-ui` window that draws before the first unlock:** no usual store, with the colours remembered.
5. **Text-to-speech bridge:** voices, speed and speaking, with a foreground "Stop reading" notification. The voice's name is this phone's.
6. **Pickers:** the system sound picker (alarm and notification sounds, plus a file); a time picker and a date picker in `plenty-ui`.
7. **Calendar reading** (the phone's calendar store, read-only): the next event, a holidays calendar's days, today's events. Calendar's own rewrite will need this too.
8. **Screen saver entry** (`DreamService` stub), keep screen on, window brightness.
9. **Notifications:**
   - Keep an app's existing channel ids.
   - A "can't be turned off here" kind on Settings › Notifications.
   - Ask whether a channel is blocked (for the warning card).
10. **`plenty-ui` pieces:**
    - Filter chips in the top bar that scroll sideways.
    - Pinned items on the plain background.
    - A group label row with a switch.
    - A warning card (title, line, "1 more…", action, accent border) other apps can use.
    - A two-way choice (Wake-up / Standard).
    - Day circles that start on the region's first day.
    - A slider (Compare times, Brightness).
    - The number keypad (Calculator's keys, reused).
    - Tonal buttons.
    - The sleep wheel stays in Clock (it's Clock's own).
11. **Plenty Connect page:**
    - "What this app sends" with one switch per kind, honoured by sync, phone-to-phone and folder sync.
    - An optional "Stays on this phone" note under the switches.
    - Permissions sections with a line under each row ("So alarms always ring" / "For the extras").
12. **Doors:** read Plenty Weather's and Plenty To Do's "today" (`SHARE_TODAY`) and hand a `plentymusic:` sound to Plenty Music, through the family doors.

**For the Plenty Connect chat** (it owns the Standard, the layout sheet and the listings):
1. **Standard §8 and §9:** syncing apps show one switch per kind under "What this app sends", and a "Stays on this phone" note listing their `phoneOnly` things. Clock is the pattern.
2. **Standard §5.3:** the warning card (when something stops an app's main job working; one card, worst first, Fix it). Clock is the first.
3. **Standard §8:** Notifications may show a kind as "Always on" when the app can't work without it.
4. **Standard §19.6:** note Declan's exception for Clock (new features in the rewrite release).
5. **Layout sheet page 2:** filter chips in the top bar can scroll sideways when there are many (Clock's groups).
6. `apps.py` and the website listing, at release: add the new features, and the ones found in the code (Quick nap and the rest in §10).
7. No server change: the `clock` collection and its kinds stay as they are.

## 13. Order of work

1. **Outline** to Declan (Plenty Core work, crates, order, time); wait for go.
2. **Plenty Core gaps** in §12, each with tests, in a new Plenty Core release. The alarms bridge, device storage and ringing come first, proven on the Pixel 9a with the sample app (alarm rings after a restart before unlock, in Do Not Disturb).
3. **The engine:** the store and record shapes, next-ring maths (with `jiff`), snooze, skip, pause, holidays and groups, sleep maths, with test vectors.
4. **Alarms tab and editor; ringing** (both screens), Prove you're awake, Are you awake?
5. **Timer, Stopwatch, World, Nightstand.**
6. **Sync:** Plenty Connect, phone to phone, folder, Share with someone.
7. **Settings,** every page in §8; Home Assistant; the morning read-out.
8. **Data:** the takeover (§9), export and import both ways, Backups, Transfer between devices.
9. **Shell:** widgets, tile, shortcuts, screen saver.
10. **Check against the inventory (§10)** with every check green, before any new feature.
11. **The new features** (§6).
12. **Release 0.21.0 (beta)** when every check passes. Release note: "Rewritten in Rust on Plenty Core. Everything is where it was. New: choose what Clock sends to Plenty Connect, a note of what stays on this phone, and a warning on the Alarms tab if something would stop your alarms ringing." Then the wrap-up, STATUS and the card.

## 14. Checks

- **Unit tests:**
  - Next-ring maths: days, set dates, once, skip next, paused, holidays, groups off, daylight saving both ways, time-zone change, the 2:30 am gap.
  - Snooze: limit, shorter each time, never under a minute.
  - Sleep zones and cycles; settings accept and reject (every range in §8).
  - Import and export both ways; record shapes against today's (vectors from 0.20.4).
  - The Stays on this phone note matches `phoneOnly`.
- **The ring check** (extend today's `tools/sizes.py` "locked" test). On the emulator and the Pixel 9a:
  - An alarm set for two minutes ahead rings on time with the app closed.
  - It rings after a restart **before unlock** (the plain screen).
  - It rings in Do Not Disturb, and at alarm volume with media muted.
  - Snooze rings again; Stop needs the slide; a timer rings with the app closed.
  - After the takeover, an alarm set in 0.20.4 rings without opening the app.
- **Takeover test:** install 0.20.4 and set up:
  - alarms of both kinds in two groups (one off), a paused date, holidays on, a snoozed alarm, a running timer and stopwatch
  - saved timers, saved times, cities
  - changed settings, a Home Assistant token
  - items in the bin, and joined to a test server
  
  Update to the new app. Everything is there, the timer is still running, the snooze rings, nothing rejoins, and the next alarm rings.
- **Household check:** a Kotlin Clock phone and the Rust Clock phone on one account sync both ways. Turning one "What this app sends" switch off stops just that kind.
- **Build and screens** (all six variants); read every screenshot, because this is the first syncing app on Plenty Core. Screens to capture: the editor, ringing, Nightstand and a full Alarms tab, not only empty tabs.
- **Accessibility:**
  - Every icon and handle spoken (the sleep wheel's description; "Work week alarms on").
  - 48dp targets; contrast (accent text on black, black on the accent, the sleep colours as 3:1 graphics).
  - Largest text with nothing cut off, the ringing screen included.

## 15. Still open

- **Paths in docs:** the card and old handover say `screens-phone/`; it's `screens/`. Clock's `CLAUDE.md` says Pixel 6a; the Standard says Pixel 9a. Fix both when the card is updated.
- **"Phone" or "device"** in the pairing and Move steps: Plenty Core's open question, not Clock's. Clock uses whatever `plenty-ui` says.
- **Crates:** `jiff`'s bundled database is the plan; if Plenty Core already carries a time zone source by then, use that instead (rule 9).

## 16. Pictures and where the files go

**Declan puts these in the inbox:**
- This handover → `/srv/plenty-inbox/4-Apps/Clock/Handovers/`
- The updated card (`README.md`) → `/srv/plenty-inbox/4-Apps/Clock/README.md` (replacing the old one)
- The pictures → `/srv/plenty-inbox/4-Apps/Clock/Designs/`
- `20261212 Plenty Clock rewrite handover 1.1.0.md` → `/srv/plenty-inbox/9-Old/`

**The pictures** (390 px wide at 2×, true black):

| Picture | Shows |
|---|---|
| `20261214 Plenty Clock Alarms.png` | The Alarms tab: chips, pinned items, groups with switches, cards (§5.1) |
| `20261214 Plenty Clock Alarms warning card.png` | The warning card (§6.3) |
| `20261214 Plenty Clock Alarm editor.png` | A wake-up alarm with the sleep wheel (§5.2) |
| `20261214 Plenty Clock Ringing.png` | The ringing screen, Slide to stop (§5.3) |
| `20261214 Plenty Clock World.png` | World with Compare times (§5.4) |
| `20261214 Plenty Clock Timer.png` | Running timers, Set a timer, saved timers (§5.5) |
| `20261214 Plenty Clock Stopwatch.png` | Laps, fastest and slowest, saved times (§5.6) |
| `20261214 Plenty Clock First open.png` | First open, one screen (§5.7) |
| `20261214 Plenty Clock First open Use Plenty Connect.png` | Use Plenty Connect? (§5.8) |
| `20261214 Plenty Clock Nightstand.png` | The nightstand (§5.9) |
| `20261214 Plenty Clock Settings main page.png` | The main page in its fixed order (§8.1) |
| `20261214 Plenty Clock Settings Alarms.png` | A Clock sub-page (§8.2) |
| `20261214 Plenty Clock Settings Plenty Connect.png` | The pattern for syncing apps (§6.1, §6.2, §8.13) |
| `20261214 Plenty Clock Settings Your data.png` | Your data (§8.13) |
| `20261214 Plenty Clock Settings Notifications.png` | Notifications with Always on (§8.11) |
| `20261214 Plenty Clock Settings Permissions.png` | Permissions in two sections (§8.12) |
| `20261214 Plenty Clock Settings Make it yours.png` | Widgets at the top (§8.13) |
