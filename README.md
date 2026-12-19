<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Clock icon">
</p>

<h1 align="center">Plenty Clock</h1>

<p align="center">
  <strong>Alarms, timers and world clocks.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-clock/releases"><img alt="Beta version" src="https://img.shields.io/github/v/release/plentysoftware/plenty-clock?include_prereleases&label=beta&color=ffcd00"></a>
  <img alt="Android 8.0 or newer" src="https://img.shields.io/badge/Android-8.0%2B-0B6E4F">
  <img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-0F1F3A">
  <img alt="No account, no ads, no tracking" src="https://img.shields.io/badge/no%20account%20·%20no%20ads%20·%20no%20tracking-grey">
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-clock/releases"><img alt="Download the APK from GitHub" src="docs/badge-download-apk.svg" height="54"></a>
  <a href="https://plentysoftware.org/apps/clock/#install"><img alt="Get it on F-Droid from the Plenty Apps repo" src="docs/badge-fdroid.svg" height="54"></a>
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-clock"><img alt="Get it on Obtainium" src="https://raw.githubusercontent.com/ImranR98/Obtainium/main/assets/graphics/badge_obtainium.png" height="62"></a>
</p>

<p align="center">
  <a href="#install">Get it</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#build">Build it</a> ·
  <a href="#help">Help</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="https://plentysoftware.org/apps/clock/">Website</a> ·
  <a href="#part-of-plenty-apps">All Plenty apps</a>
</p>


<p align="center">
  <img src="https://plentysoftware.org/apps/clock/shots/1.webp" width="200" alt="Plenty Clock: main screen">
  <img src="https://plentysoftware.org/apps/clock/shots/2.webp" width="200" alt="Plenty Clock: World, tab 2 of 4">
  <img src="https://plentysoftware.org/apps/clock/shots/3.webp" width="200" alt="Plenty Clock: Timer, tab 3 of 4">
  <img src="https://plentysoftware.org/apps/clock/shots/4.webp" width="200" alt="Plenty Clock: Stopwatch, tab 4 of 4">
</p>

Plenty Clock has your alarms, timers, stopwatch and world clocks in one simple app, and can keep them on your own Plenty Connect server so a new phone has them straight away. Rebuilt in Rust from 0.21.0, with everything it did before.

> **Beta.** Plenty Clock is in beta (versions 0.x; the badge above shows the newest). It works and people use it every day, but expect the odd rough edge, and back up anything important. Releases are marked "(beta)".
>
> **0.22.0 (beta), next:** a fix-up release on Plenty Core 0.33.0, the same shared code as every other Plenty app. It is built and checked on GitHub, and not released yet.

## What it does

- **Wake-up and standard alarms**: A wake-up alarm has a colourful sleep wheel (green for 7 to 9 hours, yellow a bit under, red well under), bedtimes between sleep cycles and a bedtime reminder. A standard alarm is for everything else.
- **Alarms your way**: Repeat on the days you pick, or ring on a set date. Your own sound (one of the phone's or a file of your own), getting louder slowly, five vibration patterns, snooze length, a snooze limit and snoozes that get shorter.
- **Groups and pausing**: Put alarms in groups ("Work week", "Night shift") and turn a whole group on or off. Pause every alarm until a day you pick, skip public holidays, or turn off just the next ring from the "upcoming alarm" notice.
- **Prove you're awake**: Type a word (or shake the phone) before an alarm stops, slide to stop so a sleepy tap can't, and "Are you awake?" a few minutes later.
- **Morning read-out**: After a wake-up alarm, a good morning read aloud: the date, the weather, today's calendar and to-dos, your next alarm and a thought for the day.
- **Home Assistant**: An alarm can start a scene as it rings ("Wake up"), lights can come on slowly before you wake, and alarm events can run your own automations, through Plenty Connect or straight to Home Assistant.
- **Next up**: Your next alarm at the top of the screen, a note if an alarm was missed, and (if you turn it on) your next calendar event.
- **Rings after a restart**: Alarms ring even if the phone restarted overnight and hasn't been unlocked yet.
- **Timers**: As many as you like at once, named, repeating if you like, and saved timers you can add, change and reorder. Plus an interval timer for workouts.
- **Stopwatch**: Laps with the fastest and slowest marked, still running when you close the app. Save laps and time with a name, then share them or save them as a file.
- **World clocks**: Other cities with how far ahead or behind they are, and Compare times: slide to any time and see it everywhere.
- **Bedside**: A big, dim nightstand clock (also the phone's screen saver), two home-screen widgets, a quick settings tile and app-icon shortcuts.
- **Plenty Connect**: Alarms, groups, timers, saved times, cities and Clock's settings saved to your household server, and back on a new phone straight away. Sync and back up with your household's own server, over an encrypted link. Scan its QR code once and every Plenty app on the phone can join; an app installed later says Welcome back and joins with a tap. Syncs every 15 minutes (or as often as you pick) and a few seconds after you change something.
- **Sync with your other phone**: no server needed. Pair two phones once with a QR code, and your alarms, timers, world clocks and settings stay the same on both, encrypted, over your Wi-Fi (or through a folder you pick).
- **Share with someone**: give an alarm or a world clock to someone else's phone with a QR code (hold it in the list, then Share with someone).
- **Alarms might not ring?**: If something would stop your alarms ringing (notifications off, alarm volume at 0, battery saving), a card on the Alarms tab says so, with Fix it.
- **Choose what Clock sends**: Four switches for Plenty Connect and your other phones: alarms and groups, timers and saved times, world clocks, and settings. A note says what never leaves this phone.
- **Little extras**: Quick nap, Make a copy, +1 min on a ringing timer, volume buttons, flip or shake to snooze, and Big words and buttons on the ringing screen.
- **Your data**: choose what to export or import, with a tick box for each part (your settings too), or move everything to a new phone by QR code over Wi-Fi.
- **Make it yours** and **Accessibility**: its own colours or the Plenty Apps family colours, any colour from a wheel, corners, spacing, date format, light, dark or true black, text size, contrast and more.
- **Privacy and security**: App lock (fingerprint, PIN or pattern) and Hide from screenshots.
- **Send feedback**: email Plenty Software (no account needed) or report it on GitHub; the app and phone details go in only if you tick them.
- **For tinkerers**: export just your settings as a readable JSON file (**Settings › Your data › Choose what to export**), bring them into another phone, and see exactly what the app stores (**Your data › What's stored**).

## Install

| | |
|---|---|
| **F-Droid** (recommended) | Add the Plenty Apps repo: on your phone, open [https://plentysoftware.org/apps/clock/](https://plentysoftware.org/apps/clock/) and tap **Add the Plenty Apps repo**, or in F-Droid go to Settings → Repositories → + and paste the link below. Then search for Plenty Clock. |
| **Obtainium** | [Add Plenty Clock to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-clock), or add `https://github.com/plentysoftware/plenty-clock`. |
| **APK** | Download it from [Releases](https://github.com/plentysoftware/plenty-clock/releases). |

```
https://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87
```

Every Plenty app is signed with the same key, so all three give you exactly the same app. To check you have the
real thing (SHA-256):

- App signing certificate: `1A:5E:1A:45:D5:A3:11:F2:80:6E:65:D2:73:CE:D9:68:AE:A7:37:F7:D7:0C:9C:5C:8E:B4:BF:E6:2A:45:D8:3B`
- F-Droid repo key: `DA:44:D6:58:27:E4:71:D6:0B:62:37:02:1C:0D:F3:62:D2:08:F9:90:46:6E:1C:71:A3:60:FD:CD:46:9E:2A:87`

## Help

### Plenty Clock

<details>
<summary><b>Will my alarm ring if the phone restarted, or is on silent?</b></summary>

Yes. Plenty Clock uses Android's own alarm clock, so alarms ring on silent, in Do Not Disturb and in battery saver, and even after an overnight restart before you've unlocked the phone.

</details>

<details>
<summary><b>My alarm was late or didn't show on the lock screen</b></summary>

In **Settings › Permissions**, allow **exact alarms** (rings at exactly the right time), **full-screen** alarms (Snooze and Stop over the lock screen) and unrestricted battery use. Some phone brands need the battery step: see [dontkillmyapp.com](https://dontkillmyapp.com/).

</details>

<details>
<summary><b>Can I wake up to my music?</b></summary>

Yes, with a song file on your phone: pick it as the alarm's sound. Playlists from Plenty Music aren't in this version.

</details>

<details>
<summary><b>What does "Next calendar event" do?</b></summary>

It's off until you turn it on. Then Clock shows your next event from the phone's calendars (Plenty Calendar's included) above your alarms. It only reads the next two weeks, on the phone, and keeps and sends nothing.

</details>

<details>
<summary><b>Do timers keep going when I close the app?</b></summary>

Yes, timers and the stopwatch keep running. Saved timers (like eggs or the washing machine) are kept with Plenty Connect; running ones stay on the phone.

</details>

<details>
<summary><b>What's the difference between a wake-up alarm and a standard alarm?</b></summary>

A wake-up alarm is for getting up. It has a sleep wheel: drag the moon to your bedtime and the sun to when you want to wake, and the colour shows how much sleep that gives you (green for 7 to 9 hours, as Australia's Sleep Health Foundation recommends for adults). It can remind you when it's time for bed, and it's the one the morning read-out follows. A standard alarm is a plain alarm for anything else.

</details>

<details>
<summary><b>How do I stop myself turning alarms off in my sleep?</b></summary>

Turn on **Prove you're awake** in **Settings**, **Waking up**: before an alarm stops you type a simple word shown on the screen (or shake the phone). **Are you awake?** asks you to tap a few minutes later, and rings again if you don't. In **Settings**, **Ringing**, **Slide to stop** (on by default) means a sleepy tap can only snooze.

</details>

<details>
<summary><b>Can my lights come on before my alarm?</b></summary>

Yes, with Home Assistant: in **Settings**, **Home Assistant**, connect through Plenty Connect (or straight to Home Assistant with an access token), choose your lights and how early they start. Clock also sends a `plenty_clock_alarm` event each time an alarm rings, snoozes or stops, for your own automations.

</details>

<details>
<summary><b>Can an alarm start a Home Assistant scene?</b></summary>

Yes. Open the alarm and choose **Start a Home Assistant scene**, then pick one, like "Wake up" or "Bedtime": it starts as the alarm rings. Through Plenty Connect, the list shows what an admin has ticked on the server's **Home Assistant** page (scenes, lights, scripts and switches), and only for people an admin has given Home Assistant. Nothing in the list? Ask an admin to tick some in **Plenty Connect › Home Assistant**. This needs Plenty Connect 0.20.0 or newer. Without a server, connect straight to Home Assistant with its address and an access token instead.

</details>

<details>
<summary><b>Can my alarms be the same on two phones without a server?</b></summary>

Yes. In **Settings › Plenty Connect › Other ways to sync**, choose **Sync with your other phone** on both phones and scan the code one shows with the other. Your alarms, timers, world clocks and Clock's settings stay the same on both whenever they're on the same Wi-Fi, encrypted from phone to phone. The last change wins, and something deleted on one phone goes to the other's recycle bin. **Sync through a folder** does the same through a folder both phones can see (a USB stick, Syncthing, a cloud folder), locked with a password.

</details>

<details>
<summary><b>How do I pause alarms for the holidays?</b></summary>

On the **Alarms** tab, tap the options button at the top and choose **Pause all alarms**, then the day they should start again. For public holidays, choose a holidays calendar in **Settings**, **Alarms**, and turn on **Skip public holidays** for the alarms that should.

</details>

<details>
<summary><b>Where does the morning read-out's weather come from?</b></summary>

From Plenty Weather on the same phone once it shares its forecast, otherwise from [Open-Meteo](https://open-meteo.com) (free, no account) for the place you choose. Open-Meteo only sees that place. The voice is your phone's own text-to-speech: choose a natural one in **Settings**, **Waking up**, **Morning read-out**.

</details>

<details>
<summary><b>Will my alarms be on my new phone?</b></summary>

With Plenty Connect, your alarms, groups, saved timers, saved stopwatch times, world clocks and Clock's settings come back on a new phone straight away. Without it, use **Move your data** (see above).

</details>

### Every Plenty app

The same in every app, so you only learn it once. Also on [the help page](https://plentysoftware.org/apps/help/).

**Getting started**

<details>
<summary><b>Is it really free? What's the catch?</b></summary>

There isn't one. Every Plenty app is free and open source (GPL-3.0): no ads, no account, no analytics, no tracking and nothing to pay for. The code is all on GitHub for anyone to read and check.

</details>

<details>
<summary><b>Do I need a server or an account?</b></summary>

No. Every app works fully on its own phone, offline. **Plenty Connect** is an optional server you can run at home so your phones and your household stay in step and backed up. Two phones of your own can also stay in step with no server at all (**Settings › Plenty Connect › Other ways to sync**). Nobody needs an account anywhere.

</details>

<details>
<summary><b>Which Android do I need?</b></summary>

Android 8 or newer, on any phone or tablet. No Google Play services needed, so they run on GrapheneOS, CalyxOS, /e/OS and LineageOS too.

</details>

<details>
<summary><b>How do I get updates?</b></summary>

If you installed from the [Plenty F-Droid repo](https://plentysoftware.org/apps/#install), F-Droid updates them for you. If you installed by hand from GitHub, download the newest APK from the app's releases and open it: it installs over the old one and keeps everything.

</details>

<details>
<summary><b>Why is it called "beta"?</b></summary>

Versions starting with 0 (like 0.20.0) are beta releases: they work, and people use them every day, but expect the odd rough edge and keep a backup of anything important. Version 1.0 means the app is finished and checked on real phones.

</details>

<details>
<summary><b>Android says the app is from an unknown source, or blocks a setting</b></summary>

That's normal for apps not from the Play Store. Allow your app store (or browser) to install apps when Android asks. On Android 13 and newer, some settings (like being the default phone app, or reading notifications) are blocked for side-loaded apps until you allow them: open **Settings › Apps ›** the app, tap the three dots at the top right, then **Allow restricted settings**, and confirm with your screen lock.

</details>

<details>
<summary><b>I had the apps before December 2026, and now there are two of each</b></summary>

The apps moved to Plenty Software, so each one has a new app ID (`org.plentysoftware.…`; it was `family.plenty.…`) and Android treats it as a new app. Install the new one, bring your things across (join Plenty Connect again, or **Move your data** in the old app and bring it in on the new one), check everything is there, then uninstall the old one. If you used the F-Droid repo, remove the old repo and add the new one: the fingerprint is the same.

</details>

**Your data**

<details>
<summary><b>Where is my data kept? Is any of it sent anywhere?</b></summary>

On your phone. It only leaves when you send it: to your own Plenty Connect server, your other phone if you pair them, an account you added (like Nextcloud or Jellyfin), or a person you share with. There is no analytics, crash reporting or advertising ID in any Plenty app.

</details>

<details>
<summary><b>How do I back up?</b></summary>

Open **Settings › Your data › Choose what to export**: tick what goes in (your data, your settings, your Plenty Connect details) and save one file, locked with a password if you like. Keep it somewhere safe, like a USB stick or a cloud folder. **Settings › Backups** makes automatic backups to a folder you pick. With Plenty Connect, your things are on your server too, and the server backs itself up every night.

</details>

<details>
<summary><b>How do I move to a new phone?</b></summary>

**With Plenty Connect:** install the apps on the new phone and join (scan the QR code in the Plenty Connect app and tap **Join all my apps**, or answer **Use Plenty Connect?** when an app starts for the first time). Everything of yours comes straight down.

**Without a server:** on the old phone, open **Settings › Your data › Move to a new phone**, and follow the steps on both phones. Both phones need the same Wi-Fi (or one phone's hotspot). It's encrypted and goes straight from phone to phone. Or save a file with **Choose what to export** on the old phone and bring it in with **Choose what to import** on the new one.

</details>

<details>
<summary><b>Can my two phones stay the same without a server?</b></summary>

Yes. In **Settings › Plenty Connect › Other ways to sync**, choose **Sync with your other phone** on both phones and scan the code one shows with the other (check both show the same six numbers). After that they stay in step whenever they're on the same Wi-Fi, encrypted from phone to phone. The last change wins, and something deleted on one phone goes to the other's recycle bin. **Sync through a folder** does the same through a folder both phones can see (a USB stick, Syncthing, a cloud folder), locked with a password. Each app's page says what it keeps in step.

</details>

<details>
<summary><b>Does bringing something in replace what I have?</b></summary>

No. Bringing things in always adds: anything with the same name is kept twice rather than written over, and nothing you have is removed. With **Choose what to import**, you tick exactly what comes back.

</details>

<details>
<summary><b>I deleted something by mistake</b></summary>

Look in **Settings › Recycle bin** (some apps have it in their menu too): deleted things wait there for 30 days. With Plenty Connect, an admin can also put back anything deleted in the last 30 days from **Recently deleted** on the server's web page or in the Plenty Connect app, and it comes back on every phone it was on.

</details>

<details>
<summary><b>What does the backup password do? I forgot it.</b></summary>

It locks every automatic backup (in **Settings › Backups**), so a copied backup is no use to anyone else. It's kept sealed by your phone's secure hardware. If you forget it, backups made with it can't be opened: nobody (us included) can get it back. Set a new one and make a fresh backup straight away.

</details>

**Plenty Connect (optional)**

<details>
<summary><b>How do I join my household's server?</b></summary>

Easiest: install the **Plenty Connect** app, scan the QR code from the server's web page (**Add a device**), then tap **Join all my apps**. Every Plenty app on the phone joins as you. Apps installed later ask **Use Plenty Connect?** when they start, or say **Welcome back**: one tap and they're in. You can also join one app on its own from its **Settings › Plenty Connect › Scan the QR code**.

</details>

<details>
<summary><b>How do I share something with my family?</b></summary>

Join Plenty Connect first. Then open the list, calendar, note, card or recipe and tap **Share** (**Who sees it**), and choose **Shared with family**: **Everyone in the household** or the people you pick, each able to edit or view only. (**On your account** keeps it to yourself on all your phones; **This phone only** keeps it off the server altogether.) You stay the owner: only you can change who it's shared with, or delete it. Taking a share away takes it off their phones. Without a server, **Share with someone** sends one thing to a phone nearby with a QR code, or through any app.

</details>

<details>
<summary><b>Something shared with me says "View only"</b></summary>

Whoever shared it chose view only. Ask them to change you to **Can edit**.

</details>

<details>
<summary><b>How do I stop syncing, or leave the server?</b></summary>

In the app's **Settings › Plenty Connect**: **Disconnect this app** stops only that app (your data stays on the server). **Leave the server** takes you off on every phone: choose to keep your data on the server, or have it deleted in 30 days. What's on your phones stays on your phones either way.

</details>

<details>
<summary><b>An app asks me to join again</b></summary>

From version 0.20.0 the link between phone and server must be encrypted, and phones that joined before Plenty Connect 0.2.0 can't do that. Scan a new code (the server's **Add a device**, or **Join all my apps** in the Plenty Connect app) and everything carries on: nothing on the phone or the server is lost.

</details>

<details>
<summary><b>Is it safe? Who can see my things on the server?</b></summary>

Only you, and the people you share with. The link between phone and server is encrypted (even at home), the data is encrypted on the server's disk, and each app signs every request with its own key. Admins run the server, but each person has their own space.

</details>

<details>
<summary><b>Where do I find the full guide?</b></summary>

The [Plenty Connect guide](https://github.com/plentysoftware/plenty-connect/blob/main/docs/guide.md) covers setting the server up, people and admins, passphrases, phones, sharing, backups, updates, Home Assistant and getting to it away from home.

</details>

**Settings and privacy**

<details>
<summary><b>Every app's settings are in the same order</b></summary>

On purpose: **Plenty Connect** (with **Other ways to sync**), **Your data**, **Backups** and the **Recycle bin**, then the app's own settings, **Notifications**, **Permissions**, **Make it yours**, **Accessibility**, **Language and region**, **Format**, **Privacy and security**, and **Help**, **Send feedback** and **About**. An app with real technical settings has **Advanced** just before Help; rows an app has nothing for aren't there (Plenty Calculator has no Plenty Connect). **Search settings** at the top finds any setting.

</details>

<details>
<summary><b>How do I lock the app?</b></summary>

Open **Settings › Privacy and security › App lock** and choose fingerprint or face, a PIN or a pattern, and how long it stays unlocked after you leave it. The PIN and pattern are kept on the phone as a salted hash. Turn on **Hide from screenshots** there too: it also blanks the app's preview in your recent apps.

</details>

<details>
<summary><b>What does the Permissions page show?</b></summary>

**Settings › Permissions** lists every permission the app uses, what it's for in plain words and whether it's allowed. Tap one to allow it, or to open Android's page for it. **App permissions** at the bottom opens all of them in Android's settings.

</details>

<details>
<summary><b>Where are units, dates and the 12 or 24-hour clock?</b></summary>

**Settings › Format**: units and measurements, currency, how dates are written, 12 or 24-hour time and the first day of the week. Each starts from your region (**Settings › Language and region**), and you can change any of them. They're the same setting in every Plenty app.

</details>

<details>
<summary><b>Can I copy my look and settings to another app or phone?</b></summary>

Yes: **Settings › Your data › Choose what to export**, tick only **Settings**, then bring the file in on the other phone with **Choose what to import**. It holds settings only (colours, layout, accessibility), never your data or anything secret. **Reset all settings** (**Your data › On this phone**) puts every setting back without touching your data or app lock.

</details>

<details>
<summary><b>Reminders or notifications come late, or not at all</b></summary>

Some phones close apps in the background to save battery. In the app's **Settings › Permissions**, allow notifications and **Alarms and reminders** if it lists them, and set battery use to **Unrestricted**. [dontkillmyapp.com](https://dontkillmyapp.com/) has steps for each phone brand.

</details>

**Problems and ideas**

<details>
<summary><b>The app closed unexpectedly</b></summary>

Sorry about that. The next time you open it, it says so and offers **Copy details**. Those details stay on your phone: nothing is sent anywhere. Paste them into **Settings › Send feedback** (email Plenty Software, or report it on GitHub) and we'll fix it.

</details>

<details>
<summary><b>How do I report a problem or suggest something?</b></summary>

**Settings › Send feedback**: **Email Plenty Software** (no account needed; tick the box to add the app and Android versions and the phone's model, and it shows exactly what goes in), or **Report on GitHub** (needs a GitHub account; everyone can see it). Or email [support@plentysoftware.org](mailto:support@plentysoftware.org) yourself. Security problems: please follow the app's **SECURITY.md** instead of a public issue.

</details>

<details>
<summary><b>Can I help?</b></summary>

Yes: report bugs, suggest ideas, or send a pull request. Every app builds with Android Studio from its GitHub repo (see **Build** on its page).

</details>

Still stuck? [Open an issue](https://github.com/plentysoftware/plenty-clock/issues/new) or email [support@plentysoftware.org](mailto:support@plentysoftware.org).

## Build

Plenty Clock is written in Rust on [Plenty Core](https://github.com/plentysoftware/plenty-core) (its screens in
[Slint](https://slint.dev)). GitHub Actions builds every APK (`.github/workflows/build.yml`); to build one yourself:

```
git clone --recurse-submodules https://github.com/plentysoftware/plenty-clock
cd plenty-clock
cargo test --workspace
(cd crates/app && cargo ndk --platform 26 -t arm64-v8a -o jniLibs build --release)
./gradlew -p android assembleDebug
```

## Credits

| Also uses | Licence |
|---|---|
| [Plenty Core](https://github.com/plentysoftware/plenty-core) | GPL-3.0 |
| [Slint](https://slint.dev/) | GPL-3.0 |

Every library it uses, with its licence: [the credits page](https://plentysoftware.org/apps/credits/).

## Privacy

No ads, no account, no analytics, no tracking. Your data stays on your phone, and on your own Plenty Connect server if you join one (or your other phone, if you pair them).

Clock only goes online for what you turn on: the morning read-out's weather from [Open-Meteo](https://open-meteo.com) (it sees only the place you chose, or nothing when Plenty Weather shares its forecast), Home Assistant (through your Plenty Connect server, or straight to your own Home Assistant; plain http only on your home network), and your Plenty Connect server.

## Part of Plenty Apps

<p align="center"><a href="https://plentysoftware.org/apps/"><img src="https://plentysoftware.org/apps/brand/plenty-apps-logo.svg" width="300" alt="Plenty Apps"></a></p>

<p align="center">A family of free, open-source, local-first Android apps. Private by design, open for anyone to
check, and built to keep working for years without anyone's cloud.</p>

<p align="center"><a href="https://plentysoftware.org/apps/talk/"><img src="https://plentysoftware.org/apps/brand/icons/talk.svg" width="52" alt="Plenty Talk" title="Plenty Talk"></a> <a href="https://plentysoftware.org/apps/phone/"><img src="https://plentysoftware.org/apps/brand/icons/phone.svg" width="52" alt="Plenty Phone" title="Plenty Phone"></a> <a href="https://plentysoftware.org/apps/messages/"><img src="https://plentysoftware.org/apps/brand/icons/messages.svg" width="52" alt="Plenty Messages" title="Plenty Messages"></a> <a href="https://plentysoftware.org/apps/contacts/"><img src="https://plentysoftware.org/apps/brand/icons/contacts.svg" width="52" alt="Plenty Contacts" title="Plenty Contacts"></a> <a href="https://plentysoftware.org/apps/calendar/"><img src="https://plentysoftware.org/apps/brand/icons/calendar.svg" width="52" alt="Plenty Calendar" title="Plenty Calendar"></a> <a href="https://plentysoftware.org/apps/notes/"><img src="https://plentysoftware.org/apps/brand/icons/notes.svg" width="52" alt="Plenty Notes" title="Plenty Notes"></a> <a href="https://plentysoftware.org/apps/to-do/"><img src="https://plentysoftware.org/apps/brand/icons/to-do.svg" width="52" alt="Plenty To Do" title="Plenty To Do"></a> <a href="https://plentysoftware.org/apps/calculator/"><img src="https://plentysoftware.org/apps/brand/icons/calculator.svg" width="52" alt="Plenty Calculator" title="Plenty Calculator"></a> <a href="https://plentysoftware.org/apps/voice-recorder/"><img src="https://plentysoftware.org/apps/brand/icons/voice-recorder.svg" width="52" alt="Plenty Voice Recorder" title="Plenty Voice Recorder"></a> <a href="https://plentysoftware.org/apps/wallet/"><img src="https://plentysoftware.org/apps/brand/icons/wallet.svg" width="52" alt="Plenty Wallet" title="Plenty Wallet"></a> <a href="https://plentysoftware.org/apps/music/"><img src="https://plentysoftware.org/apps/brand/icons/music.svg" width="52" alt="Plenty Music" title="Plenty Music"></a> <a href="https://plentysoftware.org/apps/recipes/"><img src="https://plentysoftware.org/apps/brand/icons/recipes.svg" width="52" alt="Plenty Recipes" title="Plenty Recipes"></a> <a href="https://plentysoftware.org/apps/files/"><img src="https://plentysoftware.org/apps/brand/icons/files.svg" width="52" alt="Plenty Files" title="Plenty Files"></a> <a href="https://plentysoftware.org/apps/weather/"><img src="https://plentysoftware.org/apps/brand/icons/weather.svg" width="52" alt="Plenty Weather" title="Plenty Weather"></a> <a href="https://plentysoftware.org/apps/warranty/"><img src="https://plentysoftware.org/apps/brand/icons/warranty.svg" width="52" alt="Plenty Warranty" title="Plenty Warranty"></a> <a href="https://plentysoftware.org/apps/gallery/"><img src="https://plentysoftware.org/apps/brand/icons/gallery.svg" width="52" alt="Plenty Gallery" title="Plenty Gallery"></a> <a href="https://plentysoftware.org/apps/mail/"><img src="https://plentysoftware.org/apps/brand/icons/mail.svg" width="52" alt="Plenty Mail" title="Plenty Mail"></a> <a href="https://plentysoftware.org/apps/maps/"><img src="https://plentysoftware.org/apps/brand/icons/maps.svg" width="52" alt="Plenty Maps" title="Plenty Maps"></a> <a href="https://plentysoftware.org/apps/plants/"><img src="https://plentysoftware.org/apps/brand/icons/plants.svg" width="52" alt="Plenty Plants" title="Plenty Plants"></a> <a href="https://plentysoftware.org/apps/camera/"><img src="https://plentysoftware.org/apps/brand/icons/camera.svg" width="52" alt="Plenty Camera" title="Plenty Camera"></a> <a href="https://plentysoftware.org/apps/budget/"><img src="https://plentysoftware.org/apps/brand/icons/budget.svg" width="52" alt="Plenty Budget" title="Plenty Budget"></a> <a href="https://plentysoftware.org/apps/connect/"><img src="https://plentysoftware.org/apps/brand/icons/connect.svg" width="52" alt="Plenty Connect" title="Plenty Connect"></a></p>

<p align="center"><a href="https://plentysoftware.org/apps/">See all the apps</a> · <a href="https://github.com/plentysoftware/plenty-apps">The shared code</a></p>

## Licence

GPL-3.0. See [LICENSE](LICENSE).
