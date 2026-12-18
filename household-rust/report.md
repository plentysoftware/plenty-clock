# Household check: org.plentysoftware.clock.debug

## Problems

- Fresh install after Plenty Connect was joined: the app didn't join through Use Plenty Connect?
- screenshots allowed in org.plentysoftware.clock.debug before its first start (run-as)

Screen: normal, 1080x2400, text 1x (set up by the workflow)


## Plenty Connect app first


- screenshots allowed in org.plentysoftware.connect.debug before its first start (run-as)

![Plenty Connect app: joined](shots/001-plenty-connect-app-joined.png)  
Plenty Connect app: joined

- the Plenty Connect app joined the test household


## light


![light: first open 1](shots/002-light-first-open-1.png)  
light: first open 1

![light: main screen](shots/003-light-main-screen.png)  
light: main screen

![light: tab Alarms](shots/004-light-tab-alarms.png)  
light: tab Alarms

![light: tab World](shots/005-light-tab-world.png)  
light: tab World

![light: tab Timer](shots/006-light-tab-timer.png)  
light: tab Timer

![light: tab Stopwatch](shots/007-light-tab-stopwatch.png)  
light: tab Stopwatch

![light: tab Stopwatch: Start](shots/008-light-tab-stopwatch-start.png)  
light: tab Stopwatch: Start

- light: tab Stopwatch: opened Start

![light: tab Stopwatch: Start > Settings (changed)](shots/009-light-tab-stopwatch-start-settings-changed.png)  
light: tab Stopwatch: Start > Settings (changed)

![light: tab Stopwatch: Start > Pause (changed)](shots/010-light-tab-stopwatch-start-pause-changed.png)  
light: tab Stopwatch: Start > Pause (changed)

![light: top bar Options](shots/011-light-top-bar-options.png)  
light: top bar Options

![light: settings](shots/012-light-settings.png)  
light: settings

- Settings > Options: changed something on the page

![Settings > Options (changed)](shots/013-settings-options-changed.png)  
Settings > Options (changed)

![Settings > New alarm](shots/014-settings-new-alarm.png)  
Settings > New alarm

- Settings > New alarm: opened a new screen

![Settings > New alarm > Wake-up alarm](shots/015-settings-new-alarm-wake-up-alarm.png)  
Settings > New alarm > Wake-up alarm

- Settings > New alarm > Wake-up alarm: opened a new screen

![Settings > New alarm > Wake-up alarm > Standard alarm](shots/016-settings-new-alarm-wake-up-alarm-standard-alarm.png)  
Settings > New alarm > Wake-up alarm > Standard alarm

- Settings > New alarm > Wake-up alarm > Standard alarm: opened a new screen


## Scenarios (checked on the server)


- first install, after the Plenty Connect app: {"devices": [["s1:sriKasB_xR1B8IXU2ipTwF6ZBo28RJKVfmoQQGjojIeJpWvXKg", "dev_OgWBlfyR.", "removed", null], ["s1:RPLuY85_7g2QZlK6lnIwLKmvEEuvaFjVbgVFJaWVmyKUTCFYRNI", "dev_Xt0XUOMx.", "on", null]], "records": {"alarms": {"dev_OgWBlfyR.": 1, "dev_Xt0XUOMx.": 1}}}
# The test household

- Declan (admin): the app on the emulator joins as him.
- Sam: shares a calendar (Sam's footy), a note (Holiday ideas) and a list (Camping gear) with Declan, can edit;
  keeps a diary note and a text to himself (Declan must not see them).
- The household: Family calendar (with Dinner at Nan's), School terms (a calendar link, from the server),
  Groceries shopping list, a Wi-Fi note (view only), Aunty May (a family contact), a library card in Wallet.
- Declan's old phone (removed from the server): one of each thing for every app, "From your old phone (…)". They must come back.
- Declan's work phone (still on the server): one of each, "From your other phone (…)". They stay that phone's.
- Recordings (with their audio): from the old phone, a plain one, a WAV meeting with a description, transcript and markers, a FLAC
  song idea and a 41 MB WAV lecture (sent in pieces); one from the work phone; and "Sam's voice memo" shared with Declan, view only.
- Recipes: a meal on the plan with each recipe. Warranty: a warranty. Plants: a home with a plant in it. Files: Declan's settings with two clouds, from the old phone.
- Talk: a contact, a call and a text from each phone (and the same for Contacts, Phone and Messages on their own).

## Server log
```
plenty-connect: not set up yet. Open the web page and use this setup code: TEST-HOUS-EHLD
Plenty Connect 0.34.0 on port 8787, data in /tmp/household-hTn26L
```
