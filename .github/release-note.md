**Beta release.** What's new in Plenty Clock 0.20.0:

**Home Assistant scenes when you wake**
- Each alarm can **start a Home Assistant scene** as it rings, like "Wake up" or "Bedtime": open the alarm and choose **Start a Home Assistant scene**.
- Through Plenty Connect, the list shows the scenes, lights, scripts and switches an admin has ticked on the server's Home Assistant page. Nothing there yet? Clock says to ask an admin to tick some in **Plenty Connect › Home Assistant**.
- Wake-up lights and alarm events now work through Plenty Connect too. **This needs your Plenty Connect server updated to 0.20.0.** Without a server, you can still connect straight to Home Assistant with its address and an access token (plain http only on your home network).

**Your other phone and other people**
- **Sync with your other phone**, no server needed: pair once with a QR code (Settings › Plenty Connect › Other ways to sync) and your alarms, timers, world clocks and Clock's settings stay the same on both phones, encrypted, over your Wi-Fi. Or sync through a folder, locked with a password.
- **Share with someone**: hold an alarm or a world clock and choose **Share with someone** to give it to someone else's phone with a QR code.

**Morning read-out**
- Reads **Plenty Weather's** forecast (with any weather warning) and **Plenty To Do's** to-dos for today once those apps share them, with times for to-dos that have one.
- Open-Meteo's weather now comes in your temperature units.

**Settings, the same as every Plenty app**
- Settings are in the new family order: Plenty Connect first, then Your data, Backups and the Recycle bin, Clock's own settings, Notifications, **Permissions** (now its own section, with every permission Clock uses and whether it's allowed), Make it yours (widgets are here now), Accessibility, Language and region, Format, Privacy and security, then Help, Send feedback and About.
- **Times follow Settings › Format** (12- or 24-hour), and alarm days start on the **first day of the week** you chose there.
- Your Clock settings now go in settings files, **Move to a new phone** and exports too.
- **Send feedback** lets you email Plenty Software or report on GitHub.
- Pickers, menus and dialogs look like the rest of the family, with a tick on the current choice.

**Fixes and safety**
- Text boxes have easier-to-read hints, the right keyboard and Done key, and stay above the keyboard.
- A Home Assistant address with plain http:// is only used on your home network, so your access token never crosses the internet unencrypted.
- Settings from another phone, a file or a backup are checked before they're used.
- Android's "app settings" link always opens Settings at the start.

If your phone joined Plenty Connect before server 0.2.0, Clock asks you to join again.
