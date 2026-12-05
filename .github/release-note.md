**Testing release.** What's new in Plenty Clock 0.5.0:

**Waking up**
- **Wake-up and standard alarms.** New alarms ask which kind. A wake-up alarm has a sleep wheel: drag the moon to bedtime and the sun to waking up, and the colour shows the sleep you'll get (green for 7 to 9 hours, yellow a bit under, red well under). Under it: bedtimes that wake you between sleep cycles, and a bedtime reminder.
- **Prove you're awake** (Settings, Waking up; off until you turn it on). Type a simple word (recommended) or shake the phone before an alarm stops. Snooze still works.
- **Are you awake?** A few minutes after you stop an alarm, Clock asks you to tap. No answer within a minute and it rings again.
- **Morning read-out** (off until you turn it on). After a wake-up alarm, a good morning read aloud by your phone's most natural voice: the date, the weather, today's calendar, your next alarm and, if you like, a thought for the day. Weather comes from Open-Meteo for a place you choose. Plenty Weather's forecast and Plenty To Do's to-dos join in once those apps share them.
- **Home Assistant.** Wake-up lights that come on slowly before an alarm, and a `plenty_clock_alarm` event when alarms ring, snooze or stop. Connect straight to Home Assistant now. Connecting through Plenty Connect works once the server is updated.

**Alarms**
- **Groups**: turn a set of alarms on or off at once ("Work week", "Night shift").
- **Pause all alarms** until a day you pick (Alarms tab, options), and **skip public holidays** using a holidays calendar.
- **Upcoming alarm notice** with "Turn off this time", two hours before (Settings, Notifications).
- An alarm can ring **on a set date**. There's also a **quick nap** in the options.
- **Slide to stop, tap to snooze**, five **vibration patterns**, a **snooze limit**, snoozes that **get shorter**, **flip** or **shake** to snooze, and **big words and buttons**.
- A notice when an alarm rang out with nobody stopping it.

**Timers, stopwatch and world clocks**
- **Saved timers fixed**: no more doubles (doubles already on your server are made one), a **+ Add** button, and hold one to change, move or remove it. Saved timers can **repeat** and have **their own sound**. A new timer can have a name and repeat too.
- **Interval timer** for workouts: work, rest and rounds, with beeps.
- **Stopwatch**: the play button is centred. Stop it and **Save** the laps and time with a name, then share them or save them as a file.
- **Compare times** on World: slide to any time and see it in every city.
- **Keep the screen on** while a timer or the stopwatch runs (optional).

**Bedside**
- **Nightstand**: a big, dim clock (red if you like) with your next alarm. It's also the phone's screen saver.
- Two **home-screen widgets** (clock with next alarm, and world clock), a **quick settings tile**, and **shortcuts** when you hold Clock's icon.

**Settings**
- New pages: Ringing, Waking up, Morning read-out, Bedside and widgets, Home Assistant, and **Permissions**, which shows what's allowed. Full-screen alarms moved there from Notifications.
- Clock's settings now sync with Plenty Connect, so your other phones and a new phone are set up the same. Sounds stay on each phone, and the Home Assistant token never leaves it.
- About now has What's new, credits and privacy. Help is up to date.

**Your data:** nothing is lost. Doubled saved timers and world clocks (left by older versions) are made one. The extra copies are deleted from the server too, and the copy the server had first is kept. Everything else syncs as before, with the new things (groups, saved times, settings) added.
