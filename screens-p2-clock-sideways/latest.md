# screens-p2-clock-sideways: success

- commit: 49f1d80cd47c2bae1e3c95c6ae00129d422f50e2
- ref: p2-clock
- run: https://github.com/plentysoftware/plenty-clock/actions/runs/47591511512
- time: 2026-12-06T01:47:32Z

## Errors
```
```
## End of the log
```
> Task :plenty-apps:commons:bundleLibCompileToJarDebug
> Task :plenty-apps:commons:bundleLibRuntimeToDirDebug

> Task :app:compileFossDebugKotlin
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/AlarmEditActivity.kt:549:150 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockSettingsActivity.kt:535:150 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:451:9 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:455:13 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:456:17 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:456:33 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:457:30 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:458:17 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:459:17 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:467:13 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:468:13 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:469:13 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/ClockStore.kt:469:24 Only safe (?.) or non-null asserted (!!.) calls are allowed on a nullable receiver of type 'ClockStore.Held?'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:681:13 Expression is unused.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:692:13 Expression is unused.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:891:82 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:1150:82 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/MainActivity.kt:1241:150 'static field SOFT_INPUT_ADJUST_RESIZE: Int' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/RingParts.kt:59:56 'field scaledDensity: Float' is deprecated. Deprecated in Java.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/Ringing.kt:226:44 Unnecessary safe call on a non-null receiver of type 'Intent'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/Ringing.kt:226:97 Unnecessary safe call on a non-null receiver of type 'Intent'.
w: file:///home/runner/work/plenty-clock/plenty-clock/app/src/main/kotlin/org/plentysoftware/clock/Ringing.kt:633:70 The corresponding parameter in the supertype 'BaseSimpleActivity' is named 'resultData'. This may cause problems when calling this function with named arguments.

> Task :app:compileFossDebugJavaWithJavac
> Task :app:compressFossDebugJavaRes
> Task :app:mergeFossDebugJavaResource
> Task :app:dexBuilderFossDebug
> Task :app:mergeProjectDexFossDebug
> Task :app:mergeLibDexFossDebug
> Task :app:packageFossDebug
> Task :app:createFossDebugApkListingFileRedirect
> Task :app:assembleFossDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run-1796519385663.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-clock/plenty-clock/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 2m 23s
62 actionable tasks: 62 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
/home/runner/work/plenty-clock/plenty-clock/.screens/plenty-apps/tools/screens.py:396: DeprecationWarning: Testing an element's truth value will always return True in future versions.  Use specific 'len(elem)' or 'elem is not None' test instead.
  tap(find(name) or n)          # change it back
/home/runner/work/plenty-clock/plenty-clock/.screens/plenty-apps/tools/screens.py:396: DeprecationWarning: Testing an element's truth value will always return True in future versions.  Use specific 'len(elem)' or 'elem is not None' test instead.
  tap(find(name) or n)          # change it back
Screen: sideways, 2400x1080

## light

- Settings > Plenty Connect: opened a new screen or dialog
- Settings > Plenty Connect > Scan the QR code: opened a new screen or dialog
- Settings > Plenty Connect > About Scan the QR code: opened a new screen or dialog
- Settings > Plenty Connect > Paste a join link: opened a new screen or dialog
- Settings > Other ways to sync: opened a new screen or dialog
- Settings > Other ways to sync > Sync with your other phone, Off: opened a new screen or dialog
- Settings > Other ways to sync > About Sync with your other phone: opened a new screen or dialog
- Settings > Other ways to sync > Sync through a folder, Off: opened a new screen or dialog
- Settings > Other ways to sync > About Sync through a folder: opened a new screen or dialog
- Settings > Your data: opened a new screen or dialog
- Settings > Your data > Choose what to export: opened a new screen or dialog
- Settings > Your data > About Choose what to export: opened a new screen or dialog
- Settings > Your data > Choose what to import: opened another app (com.google.android.documentsui)
- Settings > Your data > About Choose what to import: opened a new screen or dialog
- Settings > Your data > Move to a new phone: opened a new screen or dialog
- Settings > Your data > About Move to a new phone: opened a new screen or dialog
- Settings > Your data > What's stored: opened a new screen or dialog
- Settings > Your data > About What's stored: opened a new screen or dialog
- Settings > Recycle bin: opened a new screen or dialog
- Settings > Alarms: opened a new screen or dialog
- Settings > Alarms > Sound, The phone's alarm sound: opened another app (com.google.android.soundpicker)
- Settings > Alarms > About Sound: opened a new screen or dialog
- Settings > Alarms > Get louder slowly: changed something on the page
- Settings > Alarms > About Get louder slowly: opened a new screen or dialog
- Settings > Alarms > Vibration pattern, Pulse: opened a new screen or dialog
- Settings > Alarms > About Vibration pattern: opened a new screen or dialog
- Settings > Alarms > Stop ringing after, 10 min: opened a new screen or dialog
- Settings > Alarms > About Stop ringing after: opened a new screen or dialog
- Settings > Alarms > Snooze for, 10 min: opened a new screen or dialog
- Settings > Alarms > Snooze limit, No limit: opened a new screen or dialog
- Settings > Alarms > About Snooze limit: opened a new screen or dialog
- Settings > Alarms > Shorter each time: changed something on the page
- Settings > Alarms > About Shorter each time: opened a new screen or dialog
- Settings > Alarms > Holidays calendar, None: opened a new screen or dialog
- Settings > Alarms > About Holidays calendar: opened a new screen or dialog
- Settings > Alarms > Paused, Not paused: opened a new screen or dialog

## dark (true black)

- Settings > Plenty Connect: opened a new screen or dialog
- Settings > Other ways to sync: opened a new screen or dialog
- Settings > Your data: opened a new screen or dialog
- Settings > Recycle bin: opened a new screen or dialog
- Settings > Alarms: opened a new screen or dialog
- Settings > Ringing: opened a new screen or dialog
- Settings > Waking up: opened a new screen or dialog
- Settings > Timer and stopwatch: opened a new screen or dialog
- Settings > World: opened a new screen or dialog
- Settings > Nightstand: opened a new screen or dialog
- Settings > Home Assistant: opened a new screen or dialog
- Settings > Notifications: opened a new screen or dialog
- Settings > Permissions: opened a new screen or dialog
- Settings > Make it yours: opened a new screen or dialog
- Settings > Accessibility: opened a new screen or dialog
- Settings > Language and region: opened a new screen or dialog
- Settings > Format: opened a new screen or dialog
- Settings > Privacy and security: opened a new screen or dialog
- Settings > Help: opened another app (com.android.chrome)
- Settings > About: opened a new screen or dialog

## The icon on the home screen

0 problems
```
