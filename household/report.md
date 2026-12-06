# Household check: org.plentysoftware.clock.debug

## Problems

- Nothing happened after tapping **Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync now**
- Nothing happened after tapping **Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync in the background, Every 15 minutes**
- Nothing happened after tapping **Settings > Plenty Connect > Sync in the background, Every 15 minutes > About Sync in the background**
- Nothing happened after tapping **Settings > Plenty Connect > Sync in the background, Every 15 minutes > Encrypted link, On**
- Nothing happened after tapping **Settings > Plenty Connect > Sync in the background, Every 15 minutes > About Encrypted link**
Screen: normal, 1080x2400


## Plenty Connect app first


![Plenty Connect app: joined](shots/001-plenty-connect-app-joined.png)  
Plenty Connect app: joined

- the Plenty Connect app joined the test household


## light


![light: first open 1](shots/002-light-first-open-1.png)  
light: first open 1

![light: first open 2](shots/003-light-first-open-2.png)  
light: first open 2

![light: first open 3](shots/004-light-first-open-3.png)  
light: first open 3

![light: main screen](shots/005-light-main-screen.png)  
light: main screen

![light: main screen: From your other phone (alarm)](shots/006-light-main-screen-from-your-other-phone-alarm.png)  
light: main screen: From your other phone (alarm)

- light: main screen: opened From your other phone (alarm)

![light: main screen: From your other phone (alarm) > Wake-up alarm (changed)](shots/007-light-main-screen-from-your-other-phone-alarm-wake-up-alarm-.png)  
light: main screen: From your other phone (alarm) > Wake-up alarm (changed)

![light: tab Alarms, tab 1 of 4](shots/008-light-tab-alarms-tab-1-of-4.png)  
light: tab Alarms, tab 1 of 4

![light: tab Alarms, tab 1 of 4: From your other phone (alarm)](shots/009-light-tab-alarms-tab-1-of-4-from-your-other-phone-alarm.png)  
light: tab Alarms, tab 1 of 4: From your other phone (alarm)

- light: tab Alarms, tab 1 of 4: opened From your other phone (alarm)

![light: tab Alarms, tab 1 of 4: From your other phone (alarm) > Wake-up alarm (changed)](shots/010-light-tab-alarms-tab-1-of-4-from-your-other-phone-alarm-wake.png)  
light: tab Alarms, tab 1 of 4: From your other phone (alarm) > Wake-up alarm (changed)

![light: tab World, tab 2 of 4](shots/011-light-tab-world-tab-2-of-4.png)  
light: tab World, tab 2 of 4

![light: tab Timer, tab 3 of 4](shots/012-light-tab-timer-tab-3-of-4.png)  
light: tab Timer, tab 3 of 4

![light: tab Stopwatch, tab 4 of 4](shots/013-light-tab-stopwatch-tab-4-of-4.png)  
light: tab Stopwatch, tab 4 of 4

![light: settings](shots/014-light-settings.png)  
light: settings

![Settings > Plenty Connect](shots/015-settings-plenty-connect.png)  
Settings > Plenty Connect

- Settings > Plenty Connect: opened a new screen or dialog

![Settings > Plenty Connect > Sync now](shots/016-settings-plenty-connect-sync-now.png)  
Settings > Plenty Connect > Sync now

- Settings > Plenty Connect > Sync now: opened a new screen or dialog

![Settings > Plenty Connect > Sync in the background, Every 15 minutes](shots/017-settings-plenty-connect-sync-in-the-background-every-15-minu.png)  
Settings > Plenty Connect > Sync in the background, Every 15 minutes

- Settings > Plenty Connect > Sync in the background, Every 15 minutes: opened a new screen or dialog

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync now: **nothing happened**

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Sync in the background, Every 15 minutes: **nothing happened**

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > About Sync in the background: **nothing happened**

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > Encrypted link, On: **nothing happened**

- Settings > Plenty Connect > Sync in the background, Every 15 minutes > About Encrypted link: **nothing happened**


## Scenarios (checked on the server)


- first install, after the Plenty Connect app: {"devices": [["s1:KziCveM7TvA_8wigWseQ_9nMEp8Y0CqugcS6KIcedGswu2y2Wg", "dev_oSmureSj.", "removed", null], ["s1:2b8OgrFX8dekenp_ZpY_b6upAp-uCu1wE_oxWHGsfjdx6LOcMn4", "dev_qROwWG2f.", "on", null], ["s1:phycxjha1SZqnhO7fdBS3buCOh8gi9VTqUVYvS9pK2hwuvVrSbbMTtHNZ7hSwz7rMlCPj-2x", "dev_CmV2C5kk.", "on", null]], "records": {"alarms": {"(other)": 5, "dev_CmV2C5kk.": 1, "dev_qROwWG2f.": 1}}}

![reinstalled: first open 1](shots/018-reinstalled-first-open-1.png)  
reinstalled: first open 1

![reinstalled: first open 2](shots/019-reinstalled-first-open-2.png)  
reinstalled: first open 2

![reinstalled: first open 3](shots/020-reinstalled-first-open-3.png)  
reinstalled: first open 3

![reinstalled: after Use Plenty Connect](shots/021-reinstalled-after-use-plenty-connect.png)  
reinstalled: after Use Plenty Connect

- uninstalled and installed again: {"devices": [["s1:KziCveM7TvA_8wigWseQ_9nMEp8Y0CqugcS6KIcedGswu2y2Wg", "dev_oSmureSj.", "removed", null], ["s1:2b8OgrFX8dekenp_ZpY_b6upAp-uCu1wE_oxWHGsfjdx6LOcMn4", "dev_qROwWG2f.", "on", null], ["s1:phycxjha1SZqnhO7fdBS3buCOh8gi9VTqUVYvS9pK2hwuvVrSbbMTtHNZ7hSwz7rMlCPj-2x", "dev_CmV2C5kk.", "removed", "dev_5WM0HwaVZhS0"], ["s1:phycxjha1SZqnhO7fdBS3buCOh8gi9VTqUVYvS9pK2hwuvVrSbbMTtHNZ7hSwz7rMlCPj-2x", "dev_5WM0HwaV.", "on", null]], "records": {"alarms": {"(other)": 5, "dev_5WM0HwaV.": 1, "dev_qROwWG2f.": 1}}}

![reinstalled: main screen](shots/022-reinstalled-main-screen.png)  
reinstalled: main screen

![Plenty Connect page](shots/023-plenty-connect-page.png)  
Plenty Connect page

![left Plenty Connect](shots/024-left-plenty-connect.png)  
left Plenty Connect

- left and joined again: {"devices": [["s1:KziCveM7TvA_8wigWseQ_9nMEp8Y0CqugcS6KIcedGswu2y2Wg", "dev_oSmureSj.", "removed", null], ["s1:2b8OgrFX8dekenp_ZpY_b6upAp-uCu1wE_oxWHGsfjdx6LOcMn4", "dev_qROwWG2f.", "on", null], ["s1:phycxjha1SZqnhO7fdBS3buCOh8gi9VTqUVYvS9pK2hwuvVrSbbMTtHNZ7hSwz7rMlCPj-2x", "dev_CmV2C5kk.", "removed", "dev_5WM0HwaVZhS0"], ["s1:phycxjha1SZqnhO7fdBS3buCOh8gi9VTqUVYvS9pK2hwuvVrSbbMTtHNZ7hSwz7rMlCPj-2x", "dev_5WM0HwaV.", "on", null]], "records": {"alarms": {"(other)": 5, "dev_5WM0HwaV.": 1, "dev_qROwWG2f.": 1}}}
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
Plenty Connect 0.20.0 on port 8787, data in /tmp/household-YpOoHy
```
