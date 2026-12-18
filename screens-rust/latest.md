# screens-rust: cancelled

- commit: 455839a1da01b03d421bcc627ae16b5229df7b4b
- ref: rust
- run: https://github.com/plentysoftware/plenty-clock/actions/runs/50373705845
- time: 2026-12-18T20:17:06Z

## Errors
```
```
## End of the log
```
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :shell:bundleLibCompileToJarDebug
> Task :app:checkDebugDuplicateClasses
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :app:desugarDebugFileDependencies
> Task :app:mergeDebugJavaResource
> Task :app:mapDebugSourceSetPaths
> Task :shell:writeDebugAarMetadata
> Task :shell:bundleLibRuntimeToDirDebug
> Task :app:compileDebugNavigationResources
> Task :app:mergeExtDexDebug
> Task :app:checkDebugAarMetadata
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeDebugResources
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-clock/plenty-clock/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:108:9-109:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:108 to replace other declarations but no other declaration present

> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-clock/plenty-clock/android/app/src/main/AndroidManifest.xml:41:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :app:processDebugManifestForPackage
> Task :app:mergeLibDexDebug
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :app:mergeDebugNativeLibs
> Task :shell:checkDebugAarMetadata
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :shell:copyDebugJniLibsProjectAndLocalJars

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_clock.so. Run with --info option to learn more.

> Task :app:processDebugResources
> Task :shell:extractDebugAnnotations
> Task :app:dexBuilderDebug
> Task :shell:extractDeepLinksForAarDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :app:mergeProjectDexDebug
> Task :shell:mergeDebugConsumerProguardFiles
> Task :shell:prepareDebugArtProfile
> Task :shell:prepareLintJarForPublish
> Task :shell:mergeDebugJavaResource
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug

> Task :app:packageDebug
There are no .so files available to package in the APK for arm64-v8a.
There are no .so files available to package in the APK for armeabi-v7a.

> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1797623039201.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-clock/plenty-clock/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 1m 30s
63 actionable tasks: 63 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
walk: normal: Settings › Plenty Connect
walk: normal: Settings › Plenty Connect › Join Plenty Connect
walk: normal: Settings › Other ways to sync
walk: normal: Settings › Other ways to sync › Sync with another device, Off
walk: normal: Settings › Other ways to sync › Sync with another device, Off › Pair a device
walk: normal: Settings › Other ways to sync › Sync through a folder, Off
walk: normal: Settings › Other ways to sync › Sync through a folder, Off › Choose folder, None
walk: normal: Settings › Other ways to sync › Sync through a folder, Off › Lock the sync files, With the backup password
walk: normal: Settings › Your data
walk: normal: Settings › Your data › Choose what to export
walk: normal: Settings › Your data › Choose what to import
walk: normal: Settings › Your data › Transfer between devices
walk: normal: Settings › Your data › Transfer between devices › Save to a folder
walk: normal: Settings › Your data › Transfer between devices › Share
walk: normal: Settings › Your data › Transfer between devices › Send to a device nearby
walk: normal: Settings › Your data › Transfer between devices › From a file
walk: normal: Settings › Your data › What's stored
walk: normal: Settings › Backups
walk: normal: Settings › Backups › Backup folder, Not chosen
walk: normal: Settings › Backups › How often, Every day
walk: normal: Settings › Backups › Keep, The newest 7
walk: normal: Settings › Backups › Password for backups
walk: normal: Settings › Backups › Cancel
walk: normal: Settings › Backups › Back up now, Never
walk: normal: Settings › Backups › Back up now, Choose a backup folder first, or turn on a copy on Plenty Connect.
walk: normal: Settings › Recycle bin
walk: normal: Settings › Recycle bin › Use the recycle bin
walk: normal: Settings › Recycle bin › Cancel
walk: normal: Settings › Alarms
walk: normal: Settings › Alarms › Sound, The phone's alarm sound
walk: normal: Settings › Alarms › Get louder slowly
walk: normal: Settings › Alarms › Vibration pattern, Pulse
walk: normal: Settings › Alarms › Stop ringing after, 10 min
walk: normal: Settings › Alarms › Snooze for, 10 min
walk: normal: Settings › Alarms › Snooze limit, No limit
walk: normal: Settings › Alarms › Shorter each time
walk: normal: Settings › Alarms › Holidays calendar, None
walk: normal: Settings › Alarms › Paused, Not paused
```
